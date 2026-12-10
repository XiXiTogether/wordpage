use calamine::{open_workbook_from_rs, Reader, Xlsx};
use rusqlite::{Connection, OpenFlags, OptionalExtension, types::{Value as Sql, ValueRef}};
use rust_xlsxwriter::Workbook;
use serde_json::{json,Value};
use std::{collections::{HashMap,HashSet},io::Cursor,path::{Path,PathBuf},sync::Mutex};

const FIELDS:&[&str]=&["id","word","phonetic","phonetic_uk","meaning","hints","example_en","example_zh","derivatives","synonyms","phrases","compare","notes","no","group","related","page","unit","lesson","part","part_title","suspect","phonetic_src","meaning_src","seq"];
const ARRAYS:&[&str]=&["hints","derivatives","phrases","notes","related"];
const HEADERS:&[&str]=&["ID","单词","美音音标","英音音标","释义","记忆提示","英文例句","中文例句","派生词","同义词","短语","形近对比","备注","编号","分组","相关词","页码","Unit","Lesson","Part","Part标题","疑似标记"];
type Res<T> = Result<T,String>;
fn err(e:impl std::fmt::Display)->String{ e.to_string() }
fn string(v:&Value)->String {
    match v {Value::String(s)=>s.clone(), Value::Number(_) | Value::Bool(_)=>v.to_string(),_=>String::new()}
}
fn num(v:&Value)->i64 { v.as_i64().or_else(||v.as_str()?.trim().parse::<i64>().ok()).or_else(||v.as_f64().map(|x|x as i64)).unwrap_or(0) }
fn band(v:&Value)->usize {
    match v.as_str().unwrap_or("").bytes().next().unwrap_or(b'a').to_ascii_lowercase() {b'a'..=b'c'=>0,b'd'..=b'f'=>1,b'g'..=b'j'=>2,b'k'..=b'o'=>3,b'p'..=b's'=>4,b't'..=b'z'=>5,_=>6}
}
fn course(w:&Value)->(i64,i64) {
    let p=num(&w["part"]).max(1);
    (p, if p==3 {band(&w["word"]) as i64} else {num(&w["lesson"])})
}
fn sort(words:&mut [Value]) { words.sort_by_key(|w| (course(w),num(&w["seq"]),num(&w["id"]))); }
fn renumber(words:&mut [Value]) {
    sort(words);
    let mut counts=HashMap::new();
    for w in words { let n=counts.entry(course(w)).or_insert(0); *n+=1; w["seq"]=json!(*n); }
}
fn source(db:&Connection)->Res<String> { db.query_row("SELECT value FROM meta WHERE key='source'",[],|r|r.get(0)).optional().map(|x|x.unwrap_or_default()).map_err(err) }
fn load(db:&Connection)->Res<Vec<Value>> {
    let fields=FIELDS.iter().map(|k|format!("\"{k}\"")).collect::<Vec<_>>().join(",");
    let sql=format!("SELECT {fields} FROM words");
    let mut st=db.prepare(&sql).map_err(err)?;
    let rows=st.query_map([], |r| {
        let mut row=serde_json::Map::new();
        for (i,k) in FIELDS.iter().enumerate(){
            let v=match r.get_ref(i)? {
                ValueRef::Null=>Value::Null,
                ValueRef::Integer(i)=>json!(i),
                ValueRef::Real(i)=>json!(i),
                ValueRef::Text(b)|ValueRef::Blob(b)=>{
                    let s=String::from_utf8_lossy(b);
                    if ARRAYS.contains(k) {serde_json::from_str(&s).unwrap_or_else(|_|json!([]))} else {json!(s)}
                }
            };
            row.insert(k.to_string(),v);
        }
        Ok(Value::Object(row))
    }).map_err(err)?;
    let mut words=rows.collect::<Result<Vec<_>,_>>().map_err(err)?;
    sort(&mut words);Ok(words)
}
fn sqlv(k:&str,v:&Value)->Sql {
    if ARRAYS.contains(&k) {
        return if v.is_null(){Sql::Null}else{Sql::Text(v.to_string())};
    }
    match v { Value::Null=>Sql::Null,Value::Bool(b)=>Sql::Integer(i64::from(*b)),
        Value::Number(n)=>n.as_i64().map(Sql::Integer).unwrap_or_else(||Sql::Real(n.as_f64().unwrap_or_default())),
        Value::String(s)=>Sql::Text(s.clone()), _=>Sql::Text(v.to_string()) }
}
fn write_word(db:&Connection,w:&Value, insert:bool)->Res<()>{
    let args=FIELDS.iter().map(|k| sqlv(k,&w[*k])).collect::<Vec<_>>();
    let lang= if insert {
        let keys=FIELDS.iter().map(|k|format!("\"{k}\"")).collect::<Vec<_>>().join(",");
        let bind=(1..=FIELDS.len()).map(|i|format!("?{i}")).collect::<Vec<_>>().join(",");
        format!("INSERT INTO words({keys}) VALUES ({bind})")
    }else{
        let set=FIELDS.iter().enumerate().skip(1).map(|(i,k)|format!("\"{k}\"=?{}",i+1)).collect::<Vec<_>>().join(",");
        format!("UPDATE words SET {set} WHERE id=?1")
    };
    db.execute(&lang,rusqlite::params_from_iter(args)).map_err(err)?;
    Ok(())
}
fn sync_words(db:&Connection,orig:&[Value],words:&[Value])->Res<()> {
    let old:HashMap<_,_>=orig.iter().map(|w|(num(&w["id"]),w)).collect();
    let new:HashSet<_>=words.iter().map(|w|num(&w["id"])).collect();
    for id in old.keys().filter(|id|!new.contains(*id)) {
        db.execute("DELETE FROM words WHERE id=?",[id]).map_err(err)?;
    }
    for w in words {
        match old.get(&num(&w["id"])) {
            None=>write_word(db,w,true)?,
            Some(o) if **o!=*w=>write_word(db,w,false)?,
            _=>{}
        }
    }
    Ok(())
}
fn create_work_db(db:&Connection)->Res<()> {
    let fields=FIELDS.iter().map(|k| match *k {
        "id"=>r#""id" INTEGER PRIMARY KEY"#.to_string(),
        "page"|"unit"|"lesson"|"seq"=>format!("\"{k}\" INTEGER"),
        "part"=>r#""part" BLOB"#.to_string(),
        _=>format!("\"{k}\" TEXT")
    }).collect::<Vec<_>>().join(",");
    db.execute_batch(&format!("CREATE TABLE IF NOT EXISTS words({fields}); CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY,value TEXT);")).map_err(err)
}
fn initialize_words(seed:&Path,work:&mut Connection)->Res<()> {
    let original=Connection::open_with_flags(seed,OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(err)?;
    let mut words=load(&original)?;
    if words.is_empty(){return Err("内置词库为空".into())}
    renumber(&mut words);
    let tx=work.transaction().map_err(err)?;
    tx.execute("DELETE FROM words",[]).map_err(err)?;
    for word in &words { write_word(&tx,word,true)?; }
    tx.execute("INSERT OR REPLACE INTO meta(key,value) VALUES('source',?1)",[source(&original)?]).map_err(err)?;
    tx.execute("INSERT OR REPLACE INTO meta(key,value) VALUES('initialized','1')",[]).map_err(err)?;
    tx.commit().map_err(err)
}

pub struct Backend { seed:PathBuf, words_db:PathBuf, state_db:PathBuf, gate:Mutex<()> }
impl Backend {
    pub fn ensure_demo(path:&Path)->Res<()> {
        let mut db=Connection::open(path).map_err(err)?;
        create_work_db(&db)?;
        if source(&db)?=="词页演示词表" {return Ok(())}
        let data=[
            ("prioritize", "v. 优先处理；确定优先顺序", "We need to prioritize the tasks that affect the whole team.", "我们得优先处理影响整个团队的任务。"),
            ("adjust", "v. 调整；适应", "She adjusted her study plan when her work schedule changed.", "工作时间变动后，她调整了学习计划。"),
            ("reliable", "adj. 可靠的；可信赖的", "A reliable source makes an argument more convincing.", "可靠的来源能让论点更有说服力。"),
            ("maintain", "v. 维持；保养；坚持认为", "It is easier to maintain a habit when the first step is small.", "第一步越简单，习惯越容易坚持。"),
            ("gradual", "adj. 逐渐的；渐进的", "Progress was gradual, but she could see a difference by the end of the month.", "进步是慢慢发生的，但到月底她就看出了变化。"),
            ("evidence", "n. 证据；依据", "The team looked for evidence before drawing a conclusion.", "团队先找证据，再下结论。"),
            ("limited", "adj. 有限的；受限制的", "With limited time, he focused on the most useful examples.", "时间有限，他把注意力放在最有用的例子上。"),
            ("consistent", "adj. 一致的；稳定的", "A short but consistent practice session is easy to fit into the day.", "短而规律的练习容易安排进一天。"),
            ("context", "n. 上下文；背景", "The same word can mean something different in another context.", "同一个词换个语境，意思可能就变了。"),
            ("recall", "v. 回想起；召回；n. 回忆", "Try to recall the meaning before you turn over the card.", "翻卡之前，先试着回想词义。"),
            ("approach", "n. 方法；v. 接近；着手处理", "Their approach worked well on a small scale.", "他们的方法在小范围内效果不错。"),
            ("essential", "adj. 必不可少的；基本的", "Clear examples are essential when a concept is new.", "概念陌生时，清楚的例子必不可少。"),
            ("notice", "v. 注意到；n. 通知", "I noticed a pattern after comparing the two reports.", "对照两份报告后，我注意到了一个规律。"),
            ("benefit", "n. 好处；v. 受益", "Both teams benefit from sharing what they learn.", "两个团队都因分享经验而受益。"),
            ("despite", "prep. 尽管；即使", "Despite a busy week, he still made time to read.", "尽管这一周很忙，他还是抽时间读了书。"),
            ("survey", "n. 调查；v. 调查；查看", "The survey asked commuters how they chose their route.", "这项调查询问通勤者如何选择路线。"),
            ("significant", "adj. 重要的；显著的", "A small change can make a significant difference over time.", "时间一长，小小的改变也能带来明显差异。"),
            ("independent", "adj. 独立的；不受影响的", "Two independent studies reached the same conclusion.", "两项独立研究得出了相同的结论。"),
        ];
        let tx=db.transaction().map_err(err)?;
        tx.execute("DELETE FROM words",[]).map_err(err)?;
        for (i,(word,meaning,en,zh)) in data.into_iter().enumerate(){
            let id=i+1;
            write_word(&tx,&json!({"id":id,"word":word,"meaning":meaning,"example_en":en,"example_zh":zh,"part":1,"lesson":1,"seq":id}),true)?;
        }
        tx.execute("INSERT OR REPLACE INTO meta(key,value) VALUES('source','词页演示词表')",[]).map_err(err)?;
        tx.commit().map_err(err)
    }
    pub fn new(words_db:PathBuf,state_db:PathBuf)->Res<Self> {
        let dir=state_db.parent().filter(|p|!p.as_os_str().is_empty()).ok_or("没有应用数据目录")?;
        std::fs::create_dir_all(dir).map_err(err)?;
        let work=dir.join("wordpage-words.sqlite");
        if work==words_db||state_db==words_db||work==state_db {return Err("原始词库、工作词库和进度库必须分别存储".into());}
        let mut db=Connection::open(&work).map_err(err)?;
        create_work_db(&db)?;
        let init=db.query_row("SELECT value FROM meta WHERE key='initialized'",[],|r|r.get::<_,String>(0)).optional().map_err(err)?;
        if init.is_none(){initialize_words(&words_db,&mut db)?;}
        let state=Connection::open(&state_db).map_err(err)?;
        state.execute_batch("CREATE TABLE IF NOT EXISTS state(id INTEGER PRIMARY KEY CHECK(id=1),data TEXT NOT NULL); INSERT OR IGNORE INTO state VALUES(1,'{}');").map_err(err)?;
        Ok(Self {seed:words_db, words_db:work,state_db,gate:Mutex::new(())})
    }
    pub fn request(&self, method:String, path:String, body:Option<Value>)->Res<Value> {
        let url=reqwest::Url::parse(&format!("http://app.invalid{path}")).map_err(err)?;
        let data=body.unwrap_or_else(||json!({}));

        let _guard=self.gate.lock().map_err(|_|"词库暂时不可用".to_owned())?;
        if url.path()=="/api/state" {
            let db=Connection::open(&self.state_db).map_err(err)?;
            let s:String=db.query_row("SELECT data FROM state WHERE id=1",[],|r|r.get(0)).map_err(err)?;
            let mut cur=serde_json::from_str::<Value>(&s).unwrap_or_else(|_|json!({}));
            match method.as_str() {
                "GET"=>return Ok(cur),
                "POST"=>{
                    let incoming=data.as_object().ok_or("状态参数无效")?;
                    if !cur.is_object(){cur=json!({});}
                    cur.as_object_mut().unwrap().extend(incoming.clone().into_iter().filter(|(key,_)|key!="apiKey"&&key!="deepseekApiKey"));
                    db.execute("UPDATE state SET data=?1 WHERE id=1",[cur.to_string()]).map_err(err)?;
                    return Ok(json!({"ok":true}));
                }
                _=>return Err("不支持此操作".into())
            }
        }
        let mut db=Connection::open(&self.words_db).map_err(err)?;
        match (method.as_str(),url.path()) {
            ("GET","/api/status")=>{let count:i64=db.query_row("SELECT COUNT(*) FROM words",[],|r|r.get(0)).map_err(err)?; return Ok(json!({"ok":true,"words":count>0,"storage":"sqlite"}));},
            ("GET","/api/words")=>return Ok(json!({"source":source(&db)?,"words":load(&db)?})),
            ("GET","/api/export.xlsx")=>return export(&db,url.query_pairs().any(|(k,_)|k=="template")),
            ("POST","/api/reset")=>{
                initialize_words(&self.seed,&mut db)?;
                let n:i64=db.query_row("SELECT COUNT(*) FROM words",[],|r|r.get(0)).map_err(err)?;
                return Ok(json!({"ok":true,"count":n,"total":n,"words":n}));
            }
            ("POST",_)=>{}
            _=>return Err("未知词库接口".into())
        }
        let tx=db.transaction().map_err(err)?;
        let orig=load(&tx)?;
        let mut words=orig.clone();
        let response=match url.path() {
            "/api/import.xlsx"=>do_import(&mut words,&data)?,
            "/api/add"=>{
                let mut w=word_object(&data);
                let id=words.iter().map(|x|num(&x["id"])).max().unwrap_or(0)+1;
                let k=course(&w);
                let mut group=words.iter_mut().filter(|x|course(x)==k).collect::<Vec<_>>();
                group.sort_by_key(|x|(num(&x["seq"]),num(&x["id"])));
                let seq=group.iter().position(|x|num(&x["id"])==num(&data["after"])).map_or(group.len()+1,|i|i+2);
                for (i,x) in group.into_iter().enumerate(){ x["seq"]=json!(if i+1>=seq{i+2}else{i+1}); }
                w["id"]=json!(id); w["seq"]=json!(seq);
                words.push(w); json!({"ok":true,"id":id,"seq":seq})
            }
            "/api/save"=>{
                let changes=data["changes"].as_array().map(Vec::as_slice).unwrap_or(&[]);
                for item in changes {
                    let Some(i)=words.iter().position(|w|num(&w["id"])==num(&item["id"])) else {continue};
                    let before=course(&words[i]);
                    let patch=word_object(&item["patch"]);
                    for k in FIELDS.iter().filter(|k|**k!="id"&&**k!="seq"){
                        if let Some(v)=patch.get(*k){words[i][*k]=v.clone();}
                    }
                    let after=course(&words[i]);
                    if before!=after {let next=words.iter().filter(|w|course(w)==after).map(|w|num(&w["seq"])).max().unwrap_or(0)+1; words[i]["seq"]=json!(next);}
                }
                renumber(&mut words); json!({"ok":true,"saved":changes.len()})
            }
            "/api/delete"=>{
                let id=num(&data["id"]); words.retain(|w|num(&w["id"])!=id);
                renumber(&mut words);json!({"ok":true})
            }
            "/api/reorder"=>{
                let ids=data["ids"].as_array().ok_or("顺序参数无效")?.iter().map(num).collect::<Vec<_>>();
                let set:HashSet<_>=ids.iter().copied().collect();
                if ids.is_empty()||set.len()!=ids.len()||set.contains(&0){return Err("顺序参数无效".into());}
                let found=words.iter().filter(|w|set.contains(&num(&w["id"]))).collect::<Vec<_>>();
                if found.len()!=ids.len(){return Err("词条不存在".into());}
                let key=course(found[0]);
                if found.iter().any(|w|course(w)!=key) {return Err("只能调整同一课内的顺序".into());}
                if words.iter().filter(|w|course(w)==key).count()!=ids.len(){return Err("顺序需包含该课全部词条".into());}
                let order=ids.iter().enumerate().map(|(i,n)|(*n,i+1)).collect::<HashMap<_,_>>();
                for w in &mut words {if let Some(n)=order.get(&num(&w["id"])){w["seq"]=json!(n);}}
                json!({"ok":true})
            }
            "/api/swap"=>{
                let a=num(&data["idA"]);let b=num(&data["idB"]);
                if a==b{return Err("词条不存在或相同".into());}
                let i=words.iter().position(|w|num(&w["id"])==a).ok_or("词条不存在")?;
                let j=words.iter().position(|w|num(&w["id"])==b).ok_or("词条不存在")?;
                if course(&words[i])!=course(&words[j]){return Err("只能交换同一课内的词条".into());}
                let x=words[i]["seq"].clone(); words[i]["seq"]=words[j]["seq"].clone(); words[j]["seq"]=x;
                json!({"ok":true})
            }
            _=>return Err("未知词库接口".into())
        };
        sync_words(&tx,&orig,&words)?;
        tx.commit().map_err(err)?;
        Ok(response)
    }
}
fn word_object(v:&Value)->Value{
    let mut obj=serde_json::Map::new();
    for k in FIELDS {
        if let Some(x)=v.get(*k) {
            let x=if ARRAYS.contains(k)&&!x.is_array()&&!x.is_null(){json!([])}
                else if ["page","unit","lesson"].contains(k) && x.as_str().and_then(|s|s.parse::<i64>().ok()).is_some(){json!(num(x))}
                else{x.clone()};
            obj.insert(k.to_string(),x);
        }
    }
    Value::Object(obj)
}
fn list_cell(v:&Value)->String {
    v.as_array().map(|a|a.iter().map(string).filter(|s|!s.is_empty()).collect::<Vec<_>>().join("；")).unwrap_or_else(||string(v))
}
fn hints_cell(v:&Value)->String {
    v.as_array().map(|a|a.iter().map(|x|{
        let t=string(&x["type"]);
        if x.is_object(){if t.is_empty(){string(&x["text"])}else{format!("{t}：{}",string(&x["text"]))}}else{string(x)}
    }).filter(|s|!s.is_empty()).collect::<Vec<_>>().join("；")).unwrap_or_default()
}
fn export(db:&Connection,template:bool)->Res<Value>{
    let mut book=Workbook::new();
    {
        let sheet=book.add_worksheet().set_name("词库").map_err(err)?;
        for (i,h) in HEADERS.iter().enumerate(){ sheet.write_string(0,i as u16,*h).map_err(err)?; }
        if template {
            let sample=["（留空则新增）","example","/ˈɪɡzɑːmpl/","/ˈeɡzɑːmpl/","n. 例子；实例","联想：ex+ample","This is an example.","这是一个例子。","examples；exemplify","instance","for example","ex- 向外","示例备注","001","示例分组","相关词","12","1","1","1","示例",""];
            for (col,s) in sample.iter().enumerate(){sheet.write_string(1,col as u16,*s).map_err(err)?;}
        }else{
            for (i,w) in load(db)?.iter().enumerate() {
                for (col,k) in FIELDS.iter().take(HEADERS.len()).enumerate(){
                    let s=if *k=="hints"{hints_cell(&w[*k])}else if ARRAYS.contains(k){list_cell(&w[*k])}else{string(&w[*k])};
                    sheet.write_string((i+1) as u32,col as u16,s).map_err(err)?;
                }
            }
        }
    }
    Ok(json!({"bytes":book.save_to_buffer().map_err(err)?,"filename":if template{"words_template.xlsx"}else{"words.xlsx"}}))
}
fn do_import(words:&mut Vec<Value>,data:&Value)->Res<Value>{
    let bytes=data["bytes"].as_array().ok_or("没有收到 Excel 文件")?;
    if bytes.len()>25*1024*1024{return Err("Excel 文件超过 25 MB".into());}
    let bytes=bytes.iter().map(|v|v.as_u64().and_then(|n|u8::try_from(n).ok()).ok_or("Excel 字节无效")).collect::<Result<Vec<_>,_>>()?;
    let mut wb:Xlsx<_>=open_workbook_from_rs(Cursor::new(bytes)).map_err(err)?;
    let sheet=wb.worksheet_range_at(0).ok_or("Excel 中未找到工作表")?.map_err(err)?;
    let mut rows=sheet.rows();
    let head=rows.next().ok_or("Excel 内容为空")?.iter().map(|c|c.to_string().trim().to_owned()).collect::<Vec<_>>();
    let index:HashMap<_,_>=head.iter().enumerate().map(|(i,s)|(s.as_str(),i)).collect();
    if !index.contains_key("单词"){return Err("表头缺少「单词」列，请先用「导出 Excel」下载模板".into());}
    let mut by_id:HashMap<_,_>=words.iter().enumerate().map(|(i,w)|(num(&w["id"]),i)).collect();
    let mut by_word:HashMap<_,_>=words.iter().enumerate().map(|(i,w)|(string(&w["word"]).trim().to_lowercase(),i)).collect();
    let mut next_id=by_id.keys().max().copied().unwrap_or(0);
    let (mut updated,mut added,mut skipped)=(0,0,0);
    for row in rows {
        let cell=|key:&str| index.get(key).and_then(|i|row.get(*i)).map(|x|x.to_string().trim().to_owned()).unwrap_or_default();
        let word=cell("单词");
        if word.is_empty(){skipped+=1;continue;}
        let low=word.to_lowercase();
        let i=cell("ID").parse::<f64>().ok().and_then(|id|by_id.get(&(id as i64)).copied()).or_else(||by_word.get(&low).copied());
        let mut nw=if let Some(i)=i {words[i].clone()} else {json!({})};
        nw["word"]=json!(word);
        for (head,k) in HEADERS.iter().zip(FIELDS.iter()).skip(2){
            let v=cell(head);
            if v.is_empty(){continue;}
            let x:Vec<_>=v.split(['；',';','\n']).map(str::trim).filter(|x|!x.is_empty()).collect();
            nw[*k]=if *k=="hints"{
                let a=x.iter().map(|s|match s.split_once(['：',':']){
                    Some((t,v)) if ["谐音","联想","词根词缀","形近对照","记忆","助记"].contains(&t.trim())=>json!({"type":t.trim(),"text":v.trim()}),
                    _=>json!({"type":"记忆","text":s}),
                }).collect::<Vec<_>>();
                json!(a)
            }else if ARRAYS.contains(k){json!(x)}
            else if ["page","unit","lesson","part"].contains(k){v.parse::<i64>().map_or_else(|_|json!(v),|n|json!(n))}
            else{json!(v)};
        }
        if let Some(i)=i{
            let prev=string(&words[i]["word"]).to_lowercase();
            if prev!=low && by_word.get(&prev)==Some(&i) {by_word.remove(&prev);}
            by_word.insert(low,i); words[i]=nw; updated+=1;
        }else{
            next_id+=1; nw["id"]=json!(next_id);
            nw["seq"]=json!(words.iter().filter(|w|course(w)==course(&nw)).map(|w|num(&w["seq"])).max().unwrap_or(0)+1);
            by_word.insert(low,words.len()); by_id.insert(next_id,words.len()); words.push(nw); added+=1;
        }
    }
    renumber(words);
    Ok(json!({"ok":true,"updated":updated,"added":added,"skipped":skipped,"total":words.len()}))
}
