const desk=document.querySelector("#desk"), controls=document.querySelector("#controls");
const notes=document.querySelector("#notes"), tip=document.querySelector("#tooltip");
let feedbackTimer, expiry, restoreFocus;
const query= new URLSearchParams(location.search);
if (Object.hasOwn(directions, query.get("dir"))) state.dir=query.get("dir");
if (Object.hasOwn(screens, query.get("view"))) state.screen=query.get("view");
state.compare=query.has("compare");
state.fight=query.has("fight");
state.burst=query.has("burst");
state.baseline=query.has("current") && !state.compare && ["hero","bag","loot"].includes(state.screen);
if (query.has("solo")) changeMode(true);
const fit = new ResizeObserver(entries=>{
  for (const {target, contentRect} of entries) {
    if (contentRect.width) target.style.setProperty("--ratio",contentRect.width/1440);
  }
});
function toolbar(){
  const {dir,screen,compare,baseline,zoom,hero:choice,solo,burst,fight}=state;
  return `<div class="review-top">
    <div class="brand">${sign("road",26)}<div>Black Road <small>Interface studies</small></div></div>
    <div class="choices">${join(Object.entries(directions),([d,o])=>
      toggle(`dir:${d}`,`<b>${d.toUpperCase()}</b>${o.name}`,!compare&&!baseline&&d===dir,"choice"))}
      ${toggle("compare",`${sign("compare",16)} Compare`,compare)}</div>
    <div class="utility">${act("reset",sign("reset",18),"","Restore starting example")}
    ${toggle("zoom",`${sign("expand",17)}<span>${zoom?"Fit":"1:1"}</span>`,zoom)}</div>
  </div>
  <div class="review-under">
    <nav aria-label="Study screens">${join(Object.entries(screens),([k,[name,icon]])=>
      solo && k==="craft"?"":toggle("view:"+k,`${sign(icon,17)} ${name}`,k===screen))}</nav>
    <div class="switches">
      ${["bag","hero","loot"].includes(screen)?toggle("current",baseline?"Back to design":"Current UI",baseline):""}
      ${screen==="loot"&&!baseline?`${toggle("burst","Four kills",burst)}${toggle("fight","Ground Slam",fight)}
        ${act("replay",`${sign(state.replay?"pause":"play",15)} ${state.replay?"Hold":"Replay"}`,"replay-btn")}`:""}
      ${screen!=="icons"&&!baseline?`
        ${toggle("solo",`${sign("clock",15)} Solo run`,solo)}
        <label><select aria-label="Preview class" id="classpick">${join(Object.entries(heroes),([id,h])=>
          `<option value="${id}"${id===choice?" selected":""}>${h.name}</option>`)}</select>${sign("down",14)}</label>`:""}
    </div>
  </div>`;
}
const help={
  bag:"Select Details beside the equipped item to separate the swap from its set bonuses. Try a bind, or move a stack to the bank.",
  hero:"Stage your three points. The rightmost numbers include gear and active set bonuses.",
  loot:"Replay fades after 5.5 seconds. Four kills groups repeated drops. Ground Slam tests visibility during a warning.",
  craft:"Check the six ingredients for the greatsword. Choose a material to see where it drops.",
  icons:"Change size or remove color, then select a template to compare silhouettes. Sizes refer to the unscaled canvas.",
};
function notesContent(){
  const {dir,screen,compare}=state, d=directions[dir];
  if(state.baseline) return `<div class="guide"><div><h2>Current Godot client</h2>
    <p>Fixed capture of the level ${xp.level} ${heroes[scene.class].name} in the desktop client at 1440 × 900, using the study’s initial inventory and one boss drop.</p></div>
    <div><h2>Look for</h2><p>${screen==="loot"?"Notice the quantity, rarity and party window information available before the text fades.":"Check how many backpack items are visible and how far the combat stats extend below the last equipment slot."} Select a direction above to return.</p></div></div>`;
  return `<div class="guide"><div><h2>${compare?"Same moment, four approaches":d.focus}</h2>
    <p>${compare?"Select a design to enlarge it. The item, hero and staged points stay in place.":d.text}</p>
    <p class="tradeoff">${compare?"":d.trade}</p></div>
    <div><h2>${screen==="loot"?"Read the fight":screen==="icons"?"Test at game size":"Try it"}</h2><p>${help[screen]}</p>
    <p class="shortcuts"><kbd>1</kbd> – <kbd>4</kbd> Directions <kbd>I</kbd> Inventory <kbd>H</kbd> Stats <kbd>L</kbd> Loot</p></div></div>
    <div class="offline">Offline design study · Example inventory and rolls from the game catalog · No changes to your hero</div>`;
}
function render(){
  const {dir,screen,compare,zoom}=state;
  const wasZoom=desk.classList.contains("zoom");
  const lastDir=desk.querySelector(".stage")?.dataset.direction;
  const focused=restoreFocus||document.activeElement?.dataset?.do;
  if(!state.modal)restoreFocus="";
  const article=document.activeElement?.closest(".stage")?.dataset.direction;
  const oldScroll=Array.from(desk.querySelectorAll(".recipe-list")).map(el=>el.scrollTop);
  tip.hidden=true;
  fit.disconnect();
  controls.innerHTML=toolbar();
  desk.className=compare?"compare":zoom?"zoom":"";
  desk.innerHTML=join(compare?Object.keys(directions):[dir],d=>`
    <div class="view">${compare?`<header><span>${d.toUpperCase()}</span><b>${directions[d].name}</b><small>${directions[d].focus}</small></header>`:""}
      <div class="frame" style="--ratio:0.5">${compare?`<div inert>${renderStage(d)}</div>
        ${act("dir:"+d,"","enlarge","Enlarge "+directions[d].name)}`:renderStage(d)}</div></div>`);
  desk.querySelectorAll(".frame").forEach(frame=>{
    frame.style.setProperty("--ratio",frame.getBoundingClientRect().width/1440);
    fit.observe(frame);
  });
  desk.querySelectorAll(".recipe-list").forEach((el,index)=>{
    el.scrollTop=oldScroll[index]||0;
    const active=el.querySelector('[aria-pressed="true"]');
    if(active){
      const top=active.offsetTop;
      if(top<el.scrollTop || top+active.offsetHeight>el.scrollTop+el.clientHeight) el.scrollTop=top;
    }
  });
  notes.innerHTML=notesContent();
  if(zoom && (!wasZoom || lastDir!==dir)){
    const offset=desk.scrollWidth-desk.clientWidth;
    desk.scrollLeft=offset*(state.baseline ? .5 : screen==="loot"?(dir==="b"?0:1):dir==="b"?1:.5);
  }
  if(state.modal) {
    desk.querySelectorAll(".stage > :not(.veil)").forEach(child=>child.inert=true);
    desk.querySelector('[data-do="cancel"]')?.focus({preventScroll:true});
  } else if(focused){
    const root=article ? desk:controls;
    root.querySelector(`[data-do="${CSS.escape(focused)}"]:not([disabled])`)?.focus({preventScroll:true});
  }
}
function tell(text){
  clearTimeout(feedbackTimer);
  state.status=text;
  document.getElementById("announce").textContent=text;
  feedbackTimer=setTimeout(()=>{state.status=""; desk.querySelectorAll(".feedback").forEach(e=>e.remove());},1700);
}
function stopReplay(){
  clearTimeout(expiry);
  state.replay=false;
  state.received=0;
  state.collapsed=false;
}
function show(view){
  if (view==="craft"&&state.solo) return;
  state.screen=view;
  if(!["bag","hero","loot"].includes(view)) state.baseline=false;
  state.log=false;
  state.modal="";
  state.page=0;
  if(view==="bag" && !state.baseline && (!owned(state.item) || !fitItems().includes(state.item))) openItem(owned(state.item)?state.item:prize,true);
  syncPage();
}
function syncPage(){
  const idx=fitItems().indexOf(state.item);
  if(idx!==-1) state.page=Math.floor(idx/pageSize(state.dir));
}
function choose(d){
  state.dir=d;
  state.compare=false;
  state.baseline=false;
  state.modal="";
  if(d==="a" && state.pack==="worn")state.pack="backpack";
  else if(d!=="a" && worn(state.item) && state.screen==="bag")state.pack="worn";
  state.page=0;
  syncPage();
}
function dispatch(cmd) {
  const [action,arg]=cmd.split(":");
  const replayWasActive=state.replay;
  if(state.modal && !["cancel","equip","reset","dir","view"].includes(action)) return;
  if(state.baseline && !["reset","current","zoom","view","dir","compare"].includes(action)) return;
  if(action!=="history")stopReplay();
  state.status="";
  switch(action) {
    case "dir":choose(arg);break;
    case "worn":show("bag");visibleGroup("worn");break;
    case "current":state.compare=false;state.baseline=!state.baseline;state.log=false;break;
    case "view":show(arg);break;
    case "reset":{
      const {dir,screen,compare}=state;
      state={...initial(),dir,screen,compare};
      tell("Starting example restored");
      break;
    }
    case "zoom":state.zoom=!state.zoom;state.compare=false;break;
    case "compare":state.baseline=false;state.compare=!state.compare; state.zoom=false; state.page=0; if(!state.compare)syncPage();break;
    case "pack":visibleGroup(arg);break;
    case "filter":{
      state.filter=arg;state.page=0;
      const group=fitItems();
      if(group.length&&!group.includes(state.item))openItem(group[0]);
      break;
    }
    case "page":{
      const {page,pages}=currentPage(state.dir);
      state.page=Math.max(0,Math.min(pages-1,page+Number(arg)));
      const first=currentPage(state.dir).entries[0];
      if(first)openItem(first);
      break;
    }
    case "pick":openItem(arg);break;
    case "inspect":openItem(arg,true);syncPage();break;
    case "comparison":state.comparison=arg;break;
    case "details":if(possible(state.item)) {restoreFocus="details";state.modal="details";}break;
    case "equip":if(!state.modal)restoreFocus="equip";equip();break;
    case "move":moveStack();break;
    case "cancel":state.modal="";break;
    case "plus":case "minus":adjust(Number(arg),action==="plus"?1:-1);break;
    case "undo-points":state.draft=state.points.slice();break;
    case "apply-points":state.points=state.draft.slice();tell("Points applied to the preview");break;
    case "recipe":state.recipe=arg;show("craft");break;
    case "output":{
      const next=useCases(selected()).find(r=>r.output_item_id===arg);
      if(next){state.recipe=next.id;show("craft");}
      break;
    }
    case "cycle":{
      const list=Object.keys(recipes);
      state.recipe=list[(list.indexOf(state.recipe)+Number(arg)+list.length)%list.length];break;
    }
    case "scale":state.scale=Number(arg);break;
    case "gray":state.gray=!state.gray;break;
    case "solo":changeMode(!state.solo);break;
    case "fight":state.fight=!state.fight;break;
    case "burst":state.burst=!state.burst;break;
    case "history":state.log=!state.log;break;
    case "replay":
      state.log=false;
      if (!replayWasActive) {
        const count=lootEvents().length;
        state.replay=true;
        state.received=1;
        const next=()=>{
          if (state.received < count) {
            state.received++;
            render();
            schedule();
          } else {
            state.replay=false;
            state.collapsed=true;
            render();
          }
        };
        const schedule=()=>{expiry=setTimeout(next,state.received<count?760:6000);};
        schedule();
      }
      break;
    default: return;
  }
  render();
}
document.addEventListener("click",ev=>{
  const action=ev.target.closest("[data-do]")?.dataset.do;
  if(action)dispatch(action);
  else if(ev.target.classList.contains("veil")) dispatch("cancel");
});
document.addEventListener("change",ev=>{
  if(ev.target.id==="classpick" && heroes[ev.target.value]){
    state.hero=ev.target.value;
    stopReplay();
    state.modal="";
    render();
    document.querySelector("#classpick").focus({preventScroll:true});
  }
});
document.addEventListener("keydown",ev=>{
  if(ev.metaKey||ev.altKey||ev.ctrlKey||ev.target.matches("select,input,textarea"))return;
  const key=ev.key.toLowerCase();
  if(state.modal){
    if(key==="escape")dispatch("cancel");
    if(key==="tab"){
      const names=["cancel","equip"];
      const active=names.indexOf(document.activeElement?.dataset?.do);
      desk.querySelector(`.veil [data-do="${names[active===0?1:0]}"]`).focus();
      ev.preventDefault();
    }
    return;
  }
  const shortcuts={1:"dir:a",2:"dir:b",3:"dir:c",4:"dir:d",i:!state.baseline && state.screen==="loot" && lootReceipt().gear?"inspect:"+lootReceipt().gear:"view:bag",
    h:"view:hero",l:"view:loot",c:"view:craft",o:"view:icons",r:state.screen==="loot"?"replay":null,
    escape:state.baseline?"current":state.log?"history":(state.compare?"compare":state.zoom?"zoom":state.screen==="loot"?"view:bag":"view:loot")};
  if(shortcuts[key]){ ev.preventDefault();dispatch(shortcuts[key]); }
});
function floatingTip(node,x,y) {
  if(!node || !items[node.dataset.tip] || state.compare || state.modal){tip.hidden=true;return;}
  const i=items[node.dataset.tip];
  tip.innerHTML=`<b>${i.display_name}</b><span>${pretty(i.rarity)} · ${slotTitle(i)}${isLocked(i)?" · Requires "+requirements(i):worn(i.id)?" · Equipped":""}</span>`;
  tip.hidden=false;
  tip.style.left=Math.max(6,Math.min(innerWidth-tip.offsetWidth-8,x+16))+"px";
  tip.style.top=(y+20+tip.offsetHeight>innerHeight?Math.max(5,y-tip.offsetHeight-12):y+20)+"px";
}
document.addEventListener("pointermove",ev=>{if(ev.pointerType==="mouse")floatingTip(ev.target.closest("[data-tip]"),ev.clientX,ev.clientY);});
document.addEventListener("focusin",ev=>{
  if(!ev.target.matches("[data-tip]:focus-visible")){tip.hidden=true;return;}
  const b=ev.target.getBoundingClientRect();floatingTip(ev.target,b.left,b.bottom);
});
document.addEventListener("scroll",()=>{tip.hidden=true;},true);
document.addEventListener("pointerleave",()=>{tip.hidden=true;});
render();
