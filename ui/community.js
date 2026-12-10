'use strict';
const $ = id => document.getElementById(id);
const invoke = window.__TAURI__.core.invoke;
const win = (action, stripHeight) => invoke('desktop_window', {action, stripHeight});
const api = (path, body) => invoke('desktop_api', {method:body===undefined?'GET':'POST',path,body:body??null});
const intervals=[1,2,4,7,15,30];
const status = text => { $('feedback').textContent=text; };
const show=(id,on)=>{$(id).hidden=!on;};
let words=[], state={}, mode='recite', layout='home', queue=[], index=0, revealed=false, finished=false, round=1, currentToken;
let saving=Promise.resolve(), renderStamp=0;
const records=()=>state.records??={};
const word=()=>queue[index];
const quota=()=>Math.max(1,Math.min(500,Math.trunc(Number($('quota').value))||100));
function persist(){
  state.mode=mode;state.quota=quota();
  const snapshot=JSON.parse(JSON.stringify(state));
  saving=saving.catch(()=>{}).then(()=>api('/api/state',snapshot)).catch(e=>status('没有保存成功：'+e));
  return saving;
}

function lessonGroups(){
  const groups=new Map();
  for(const w of words){
    const part=Math.max(1,Number(w.part)||1);
    const bands=['A–C','D–F','G–J','K–O','P–S','T–Z'];
    const first=(w.word||'a')[0].toUpperCase();
    const lesson=part===3?(bands.find(range=>first.length===1&&first>=range[0]&&first<=range[2])||'其他'):(Number(w.lesson)||'未分组');
    const key=JSON.stringify([part,lesson]);
    if(!groups.has(key))groups.set(key,{label:'Part '+part+' · '+(part===3||lesson==='未分组'?lesson:'Lesson '+lesson),words:[]});
    groups.get(key).words.push(w);
  }
  return groups;
}
function labelElement(tag,text){
  const element=document.createElement(tag);
  element.textContent=text;
  return element;
}
let menuLesson, lessonTrigger;
function closeLessonMenu(){ $('lesson-menu').hidden=true;menuLesson=null; }
function showLessonWords(lesson,trigger){
  closeLessonMenu();
  const d=$('lesson-dialog');
  $('lesson-title').textContent=lesson.label;
  $('lesson-size').textContent=lesson.words.length+' 个单词';
  const rows=lesson.words.map(w=>{
    const row=document.createElement('tr');
    const en=labelElement('th',w.word);en.scope='row';en.lang='en';
    row.append(en,labelElement('td',w.meaning||'未填写中文释义'));
    return row;
  });
  $('lesson-words').replaceChildren(...rows);
  lessonTrigger=trigger;
  d.showModal();
  $('lesson-scroll').scrollTop=0;
  $('lesson-close').focus();
}
function lessonBar(label,n,total){
  const wrap=document.createElement('div');wrap.className='lesson-meter';
  const caption=labelElement('span',label+' '+n+' / '+total);
  const bar=document.createElement('progress');
  bar.max=total;bar.value=n;bar.setAttribute('aria-label',label);
  wrap.append(caption,bar);
  return wrap;
}
function renderLessons(){
  closeLessonMenu();
  const container=$('lesson-grid');
  container.replaceChildren();
  for(const lesson of lessonGroups().values()){
    const card=document.createElement('article');
    card.className='lesson-card';card.tabIndex=0;
    card.setAttribute('aria-label',lesson.label);
    const total=lesson.words.length;
    const known=lesson.words.filter(w=>state.recognition?.[w.id]===true).length;
    const familiar=lesson.words.filter(w=>state.familiar?.[w.id]===true).length;
    const title=labelElement('h3',lesson.label);
    const open=labelElement('button','查看词表');
    open.type='button';open.className='lesson-open';
    open.onclick=()=>showLessonWords(lesson,open);
    open.ondblclick=e=>e.stopPropagation();
    card.append(title,lessonBar('认识',known,total),lessonBar('熟悉',familiar,total),open);
    card.ondblclick=()=>showLessonWords(lesson,card);
    function context(x,y){
      const menu=$('lesson-menu');
      menuLesson={lesson,trigger:card};
      menu.hidden=false;
      const bounds=menu.getBoundingClientRect();
      menu.style.left=Math.max(0,Math.min(x,innerWidth-bounds.width))+'px';
      menu.style.top=Math.max(0,Math.min(y,innerHeight-bounds.height))+'px';
      $('lesson-menu-open').focus();
    }
    card.oncontextmenu=e=>{e.preventDefault();context(e.clientX,e.clientY);};
    card.onkeydown=e=>{
      if(e.target!==card)return;
      if(e.key==='Enter'){e.preventDefault();showLessonWords(lesson,card);}
      if(e.key==='ContextMenu'||(e.shiftKey&&e.key==='F10')){
        e.preventDefault();
        const pos=card.getBoundingClientRect();context(pos.left,pos.top);
      }
    };
    container.append(card);
  }
}
$('lesson-menu-open').onclick=()=>{if(menuLesson)showLessonWords(menuLesson.lesson,menuLesson.trigger);};
$('lesson-close').onclick=()=>$('lesson-dialog').close();
$('lesson-dialog').onclose=()=>lessonTrigger?.focus();
document.addEventListener('pointerdown',e=>{if(!$('lesson-menu').contains(e.target))closeLessonMenu();});
document.addEventListener('keydown',e=>{
  if(e.key==='Escape'&&menuLesson){const card=menuLesson.trigger;closeLessonMenu();card.focus();}
});

function home(){
  show('card',false);show('home',true);
  const studied=words.filter(w=>records()[w.id]);
  $('total').textContent=words.length;$('learned').textContent=studied.length;
  $('due').textContent=studied.filter(w=>records()[w.id].due<=round).length;
  renderLessons();
  $('recite').setAttribute('aria-pressed',mode==='recite');
  $('recall').setAttribute('aria-pressed',mode==='recall');
  $('mode-detail').textContent=mode==='recite'?'直接看中英文，翻到下一张就记录。':'先想意思，再按 ↓ 揭晓并自评。';
}
function prepareQueue(){
  const review=words.filter(w=>records()[w.id]?.due<=round).sort((a,b)=>records()[a.id].due-records()[b.id].due);
  const remaining=Math.max(0,quota()-words.filter(w=>records()[w.id]?.first===round).length);
  return review.concat(words.filter(w=>!records()[w.id]).slice(0,remaining));
}
async function start(compact){
  queue=prepareQueue();index=0;revealed=false;finished=false;
  if(!queue.length){status('这一轮已学完。下次打开再继续。');return;}
  layout=compact?'strip':'full';
  if(compact) await win('compact');
  await render();
}
async function render(){
  const stamp=++renderStamp;
  const w=word();
  const compact=layout==='strip'||layout==='expand';
  const answer=mode==='recite'||revealed;
  show('home',false);show('card',true);
  $('card').className=[compact?'compact':'',layout==='strip'?'strip':'',mode==='recall'?'recalling':''].join(' ');
  $('word').textContent=finished?'本轮已完成':w?.word||'';
  $('count').textContent=finished?'':(index+1)+' / '+queue.length;
  $('meaning').textContent=finished?'下次打开时，到期的旧词会排在新词前。':answer?(w?.meaning||'未填写中文释义'):'';
  $('en').textContent=answer?w?.example_en||'':'';
  $('zh').textContent=answer?w?.example_zh||'':'';
  show('sentence',!finished&&answer&&layout!=='strip'&&!!(w?.example_en||w?.example_zh));
  show('reveal',!finished&&mode==='recall'&&!revealed);
  show('miss',!finished&&mode==='recall'&&revealed);show('know',!finished&&mode==='recall'&&revealed);
  $('prev').disabled=finished||index===0;$('next').disabled=finished;
  $('expand').setAttribute('aria-label',layout==='strip'?'展开小窗':'收起成小条');
  $('expand').title=$('expand').getAttribute('aria-label');
  $('expand-path').setAttribute('d',layout==='strip'?'M14 4h6v6m0-6-6 6M10 20H4v-6m0 6 6-6':'M20 4l-6 6m0-5v5h5M4 20l6-6m0 5v-5H5');
  if(layout==='expand') await win('reveal-answer');
  if(layout==='strip'){
    const size=answer||finished ? Math.max(68,Math.min(125,$('meaning').scrollHeight+53)) : 0;
    if(stamp===renderStamp) await win(size?'show-strip-meaning':'hide-answer',size||undefined);
  }
}
function mark(known){
  if(finished||!word()) return;
  const id=word().id, previous=records()[id];
  let changed=false;
  if(mode==='recite'&&(layout==='strip'||layout==='expand')&&state.familiar?.[id]!==true){
    (state.familiar??={})[id]=true;changed=true;
  }
  if(mode==='recall'&&state.recognition?.[id]!==known){
    (state.recognition??={})[id]=known;changed=true;
  }
  if(!previous||previous.last!==round){
    const step=known?Math.min(intervals.length-1,(previous?.step??-1)+1):0;
    records()[id]={first:previous?.first??round,last:round,due:round+intervals[step],step};
    changed=true;
  } else if(!known && previous.due>round+1){
    previous.due=round+1;previous.step=0;changed=true;
  }
  if(changed)persist();
  if(index+1<queue.length) index++;else finished=true;
  revealed=false;
  return render();
}
async function back(){
  if(layout==='expand'||layout==='strip') await win('full');
  layout='home';home();
}
function act(fn){return Promise.resolve().then(fn).catch(e=>{status(String(e));if(layout!=='home')back().catch(()=>{});});}
$('recite').onclick=()=>{mode='recite';home();persist();};
$('recall').onclick=()=>{mode='recall';home();persist();};
$('quota').onchange=()=>{$('quota').value=quota();persist();};
$('start').onclick=()=>act(()=>start(false));
$('start-mini').onclick=()=>act(()=>start(true));
$('back').onclick=()=>act(back);
$('expand').onclick=()=>act(async()=>{layout=layout==='strip'?'expand':'strip';await render();});
$('word').onpointerdown=e=>{if(e.button===0&&(layout==='strip'||layout==='expand'))win('drag').catch(()=>{});};
$('prev').onclick=()=>act(()=>{if(index>0&&!finished){index--;revealed=false;return render();}});
$('next').onclick=()=>{if(mode==='recite')act(()=>mark(true));};
$('reveal').onclick=()=>act(()=>{revealed=true;return render();});
$('know').onclick=()=>act(()=>mark(true));$('miss').onclick=()=>act(()=>mark(false));
document.addEventListener('keydown',e=>{
  if(layout==='home'||e.repeat||e.altKey||e.ctrlKey||e.metaKey)return;
  if(e.key==='Escape'){e.preventDefault();act(back);return;}
  if(finished)return;
  if(e.key==='ArrowDown'&&mode==='recall'){e.preventDefault();act(()=>{revealed=true;if(layout==='strip')layout='expand';return render();});}
  if(e.key==='ArrowLeft'){e.preventDefault();$('prev').click();}
  if(e.key==='ArrowRight'&&mode==='recite'){e.preventDefault();$('next').click();}
  if(revealed&&mode==='recall'&&(e.key==='1'||e.key==='2')){e.preventDefault();act(()=>mark(e.key==='2'));}
});
$('template').onclick=()=>act(async()=>{
  const out=await api('/api/export.xlsx?template=1');
  const url=URL.createObjectURL(new Blob([Uint8Array.from(out.bytes)],{type:'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet'}));
  const a=document.createElement('a');a.href=url;a.download='词页词表模板.xlsx';a.click();setTimeout(()=>URL.revokeObjectURL(url),2000);
});
$('import-button').onclick=()=>$('import').click();
$('import').onchange=()=>act(async()=>{
  const file=$('import').files[0];if(!file)return;
  if(file.size>12*1024*1024){status('每次最多导入 12 MB，请拆成几个表格。');return;}
  status('正在导入…');
  try{
    await api('/api/import.xlsx',{bytes:Array.from(new Uint8Array(await file.arrayBuffer()))});
    words=(await api('/api/words')).words;home();status('已导入，词库现有 '+words.length+' 个词。');
  }finally{$('import').value='';}
});
act(async()=>{
  [state,currentToken]=await Promise.all([api('/api/state'),invoke('desktop_run_id')]);
  words=(await api('/api/words')).words;
  mode=state.mode==='recall'?'recall':'recite';$('quota').value=state.quota||100;
  round=Math.max(1,Number(state.round)||1);
  if(state.token&&state.token!==currentToken)round++;
  state.token=currentToken;state.round=round;home();await persist();
});
