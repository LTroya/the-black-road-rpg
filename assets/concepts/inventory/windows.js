// Shared components, with a different reading order and density in each direction.
const join = (list, fn) => list.map(fn).join("");
const act = (action, label, css="", title="", disabled=false) =>
  `<button type="button" data-do="${clean(action)}" class="${css}"${title?` aria-label="${clean(title)}" title="${clean(title)}"`:""}${disabled?" disabled":""}>${label}</button>`;
const toggle = (action, text, active, css="") =>
  `<button type="button" data-do="${action}" class="${css}" aria-pressed="${!!active}">${text}</button>`;
const section = (title, side="")=>`<div class="section"><h3>${title}</h3>${side}</div>`;
const divide = (icon="star")=>`<span class="rule">${sign(icon,17)}</span>`;
const rarityLine = i=>`<span class="rarity ${i.rarity}">${quality(i)}${pretty(i.rarity)}</span>`;
const typeLine = i=>`<div class="kind">${rarityLine(i)}<span>·</span>${slotTitle(i)}</div>`;
const portrait = (full=false) => `<img alt="" draggable="false" class="${full?"figure":"portrait"}" src="${imagePath(`${codex}${hero().rig}/hero${full?"":"-portrait"}.webp`)}">`;
const amount = id => qty.get(id)>1?`<span class="qty">${qty.get(id)}</span>`:"";
const seal = id => highlights.has(id)&&!state.bound.has(id)&&!isInBank(id)?`<span class="fresh"></span>`:"";
const isLocked = i => i.equip_slot && !possible(i.id) && !worn(i.id) && requirements(i);
const safeMode = ()=>state.solo?`<span class="session">Solo · Run only</span>`:"";
const gold = d=>`<span class="money">${state.solo?sign("clock",18):artwork("@gold",d,26)}${price()}</span>`;
function tile(id,d,css="",action="pick",opts={}) {
  const i = items[id];
  if (!i) return `<span class="tile empty ${css}" aria-hidden="true"></span>`;
  const lit = !opts.noSelection && state.item===id;
  const title = `${i.display_name}${qty.get(id)>1?" ×"+qty.get(id):""} · ${pretty(i.rarity)} · ${slotTitle(i)}${worn(id)?" · Equipped":isLocked(i)?" · Requires "+requirements(i):""}`;
  return `<button type="button" class="tile ${css} ${i.rarity}${lit?" chosen":""}" data-do="${action}:${id}" data-tip="${id}" aria-label="${clean(title)}" ${lit?'aria-current="true"':""}>
    ${artwork(id,d)}${opts.bare?"":`${amount(id)}${quality(i)}${seal(id)}${isLocked(i)?sign("lock",14):""}`}</button>`;
}
function xpBar() {
  return `<div class="xp"><div><span>Level ${xp.level}</span><span>${fmt(xp.into_level)} / ${fmt(xp.to_next)} XP</span></div>
    <div class="track"><i style="width:${100*xp.into_level/xp.to_next}%"></i></div></div>`;
}
function tabs(d) {
  return `<nav class="ingame" aria-label="Game windows">${join(["bag","hero",...state.solo?[]:["craft"]],key=>
    toggle(`view:${key}`,`${sign(screens[key][1],18)}${screens[key][0]}${key==="hero" && snapshot(state.draft).points?`<b>${snapshot(state.draft).points}</b>`:""}`,state.screen===key))}</nav>`;
}
const closer = () => act("view:loot",sign("close",22),"close","Close window and see loot");
function packTabs(d) {
  return `<nav class="packs" aria-label="Storage">${join(["backpack",...state.solo?[]:["bank"],...d==="a"?[]:["worn"]],key=>{
    const count=key==="worn"?build().worn.length:state[key].length;
    return toggle(`pack:${key}`,`${d==="a"?artwork("@"+key,d,30):""}${key==="worn"?"Worn":pretty(key)} <small>${count}${key==="worn"?"":`/${capacity[key]}`}</small>`,key===state.pack);
  })}</nav>`;
}
function filterBar() {
  return state.pack==="worn"?`<div class="equipped-caption">Equipped · ${slots.length} slots</div>`:
    `<nav class="filters" aria-label="Filter inventory">${join(Object.entries(filters),([key,name])=>toggle(`filter:${key}`,name,state.filter===key))}</nav>`;
}
function paging(pages, page) {
  return `<div class="pager">${act("page:-1",sign("left",18),"","Previous page",page===0)}<span>${page+1} / ${pages}</span>${act("page:1",sign("right",18),"","Next page",page===pages-1)}</div>`;
}
const pageSize = d => ({a:30,b:30,c:7,d:20})[d];
function currentPage(d) {
  const all=fitItems(), size=pageSize(d);
  const pages=Math.max(1,Math.ceil((state.filter==="all" && state.pack!=="worn" && d!=="c"?capacity[state.pack]:all.length)/size));
  const page=state.compare?Math.floor(Math.max(0,all.indexOf(state.item))/size):Math.min(pages-1,state.page);
  return {page,pages,all,entries:all.slice(page*size,(page+1)*size)};
}
function bagGrid(d) {
  const {entries,all,page,pages}=currentPage(d);
  const count=state.filter==="all" && state.pack!=="worn" ? Math.min(pageSize(d),capacity[state.pack]-page*pageSize(d)) : entries.length;
  return `<div class="grid-wrap"><div class="slots${state.pack==="worn"?" equipped-row":""}">${join(Array.from({length:count}),(_,i)=>{
    const id=entries[i];
    const cell=tile(id,d);
    return state.pack!=="worn"?cell:`<div class="named-cell">${cell}<small>${label(slots[i])}</small></div>`;
  })}</div>${entries.length===0?`<div class="empty-note">${all.length?"Free space":"No matching items"}${act(all.length?"page:-1":"filter:all",all.length?"Previous page":"Show all","outline")}</div>`:""}</div>
  <div class="bag-foot">${pages>1?paging(pages,page):state.pack==="worn"?`<span>Choose a slot to inspect it</span>`:`<span class="legend"><i></i> Recent drop</span>`}
  ${state.pack==="worn"?"":`<span>${state.filter==="all"?`${capacity[state.pack]-state[state.pack].length} free slot${capacity[state.pack]-state[state.pack].length===1?"":"s"}`:`${all.length} shown`}</span>`}</div>`;
}
function paperDoll(d) {
  const positions=[2,3,4,0,5,6,7,1];
  const side = ids=>`<div class="sockets">${join(ids,k=>tile(build().worn[k],d,"socket","inspect"))}</div>`;
  return `<div class="doll"><div class="statue">${portrait(true)}</div>${side(positions.slice(0,4))}${side(positions.slice(4))}</div>`;
}
function belt(d) {
  return `<div class="belt">${join(activeBelt(),(id,k)=>`
    <div class="belt-cell">${tile(id,d,"belt-tile","inspect",{bare:true,noSelection:true})}
    <kbd>${k+1}</kbd><b>${state.solo?"∞":qty.get(id)}</b></div>`)}${activeBelt().length?"":"<small>No potions in backpack</small>"}</div>`;
}
function getTier(i) {
  if(!i.set_id) return null;
  const id=i.set_id, set=sets[id];
  const before=setCount(id), after=possible(i.id)?setCount(id,build().swap[i.id]):before;
  const tier=set.tiers.find(t=>t.pieces_required>before)||set.tiers.at(-1);
  return {set,before,after,tier,max:setLimit(id)};
}
function setNote(i, compact=false) {
  const tier=getTier(i);
  if(!tier) return "";
  const {set,before,after,max}=tier;
  const unlock=after>before && tier.tier.pieces_required<=after;
  return `<div class="set-note${unlock?" unlock":""}"><div><b>${set.display_name}</b>
    <span>${before}${before!==after?` ${sign("arrow",16)} ${after}`:""} / ${max}</span></div>
    ${compact?"":`<small>${tier.tier.pieces_required} pc · ${modifiers(tier.tier.stat_modifiers)}</small>`}</div>`;
}
function tierList(id,preview) {
  if (!id) return "";
  const set=sets[id], count=setCount(id);
  return `<div class="tier-list">${section(set.display_name,`<b>${count} / ${setLimit(id)}</b>`)}
    <div class="pieces">${join(Array.from({length:setLimit(id)}),(_,index)=>`<div class="piece ${index<count?"active":index===count && preview && possible(preview)?"next":""}"></div>`)}</div>
    ${join(set.tiers,t=>{
      const on=currentSet(id)?.active_tiers.includes(t.pieces_required);
      const gain=preview && possible(preview) && currentSet(id,build().swap[preview])?.active_tiers.includes(t.pieces_required);
      return `<div class="tier ${on?"on":gain?"gain":""}">
        <span>${on?sign("check"):t.pieces_required}</span>
        <div><b>${t.pieces_required} pieces · ${on?"Active":gain?"On equip":"Locked"}</b><small>${modifiers(t.stat_modifiers)}</small>${t.granted_passive?`<small>${pretty(t.granted_passive)}</small>`:""}</div></div>`;
    })}</div>`;
}
function allSets(d) {
  const ordered=[...build().sets].sort((a,b)=>b.pieces_equipped-a.pieces_equipped);
  return `<div class="bonuses">${join(ordered,s=>`<div>${section(s.display_name,`<b>${s.pieces_equipped} / ${setLimit(s.set_id)}</b>`)}
    <div class="pieces">${join(Array.from({length:setLimit(s.set_id)}),(_,k)=>`<div class="piece ${k<s.pieces_equipped?"active":""}"></div>`)}</div>
    ${join(sets[s.set_id].tiers,t=>`<small class="${s.active_tiers.includes(t.pieces_required)?"on":""}">${t.pieces_required} pc · ${modifiers(t.stat_modifiers)}</small>`)}</div>`)}</div>`;
}
function useCases(i) {
  return Object.values(recipes).filter(r=>r.ingredients.some(v=>v.item_template_id===i.id));
}
function source(i) {
  const sources=STUDY.sources[i.id] || [];
  return sources.length?`<div class="source"><small>Found on</small>${sources.join(" · ")}</div>`:"";
}
function facts(i,d) {
  if (i.equip_slot) {
    return `<div class="facts">${join(i.stat_modifiers,m=>`<div class="stat-line"><span>${label(m.stat)}</span><b class="positive">${modifier(m)}</b></div>`)}
      ${isLocked(i)?`<p class="need">${sign("lock",16)} Requires ${requirements(i)}</p>`:requirements(i)?`<small>Requires ${requirements(i)}</small>`:""}</div>`;
  }
  const co=i.consumable;
  const use=useCases(i);
  return `<div class="facts"><p>${clean(i.description)}</p>
    ${co?`<div class="stat-line"><span>${pretty(co.cooldown_group)} cooldown</span><b>${co.cooldown_secs}s</b></div><small>Level ${co.required_level} · ${isInBank(i.id)?"Move to backpack for belt":"Belt "+(activeBelt().indexOf(i.id)+1)}</small>`:""}
    ${d!=="d" && use.length && !state.solo?`<small>Used in ${use.length} recipe${use.length>1?"s":""}</small>
      ${act("recipe:"+use[0].id,`${items[use[0].output_item_id].display_name} ${sign("right",15)}`,"recipe-link")}`:""}</div>`;
}
function comparison(i,d) {
  const other=getOther(i.id);
  if (!other) return facts(i,d);
  return `<div class="comparison">
    <div class="subtabs">${toggle("comparison:total","Net change",state.comparison==="total")}${toggle("comparison:item","Item stats",state.comparison==="item")}</div>
    ${state.comparison==="total"?`<div class="against">${artwork(other,d,26)} <span>vs. ${items[other].display_name}</span>${act("details",`Details ${sign("right",14)}`,"details-btn","See both items and all changes")}</div>
      <div class="changes">${join(diffs(i.id),([key,delta])=>`<div class="stat-line"><span>${label(key)}</span><b class="${delta>0?"positive":"negative"}">${summary(delta,key,true)}</b></div>`)}</div>`
      :facts(i,d)}
  </div>`;
}
function itemActions(i,d) {
  const id=i.id, inVault=isInBank(id);
  const alt=Object.keys(build().swap).find(x=>getOther(x)===id && owned(x));
  const swap = alt ? act(`inspect:${alt}`,`${sign("swap",17)} Compare`,"primary") : act("view:hero","Hero stats","primary");
  const next=possible(id)?act("equip",`${sign("shield",17)} Equip`,"primary"):isLocked(i)?act("none",`${sign("lock",16)} Locked`,"primary",requirements(i),true):"";
  const stash = state.solo ? "" : act("move",`${sign(inVault?"bag":"bank",17)} ${inVault?"To backpack":"To bank"}`,next?"outline":"primary");
  return `<div class="item-actions">${worn(id)?swap:`${next && inVault && isLocked(i)?"":next}${stash}${!next && !stash?act("view:hero","Hero stats","primary"):""}`}</div>`;
}
function ownership(i) {
  return `<div class="ownership">${worn(i.id)?`${sign("check",15)} Equipped · `:binding(i.id)==="party_window" && !state.solo?sign("clock",16):""}${bindText(i)}</div>`;
}
function itemHeader(i,d,sz) {
  return `<div class="item-head ${i.rarity}">${sz?`<div class="big-art">${artwork(i.id,d,sz)}</div>`:""}<div>${typeLine(i)}<h2>${i.display_name}</h2></div></div>`;
}
function inspector(d) {
  if(!fitItems().length) return `<div class="inspector no-choice">${sign("bag",42)}<h3>No item selected</h3>
    <small>Change filters or choose another storage tab.</small></div>`;
  const i=selected();
  const b=d==="b", c=d==="c";
  return `<div class="inspector ${i.rarity}">${itemHeader(i,d,b?57:c?137:d==="a"?94:0)}
    ${c?`<div class="journal-caption">${i.equip_slot?clean(i.description):""}</div>`:""}
    ${d!=="d"?setNote(i,b):""}${comparison(i,d)}
    ${!possible(i.id) && (!i.equip_slot || (!b && !c))?source(i):""}
    <div class="item-bottom">${ownership(i)}${itemActions(i,d)}</div></div>`;
}
function pointsLeft(){
  const n = snapshot(state.draft).points;
  return `<span class="points-left">${n} point${n===1?"":"s"} left</span>`;
}
function pointRows() {
  const staged=stats(state.build,state.draft);
  return `<div class="attributes">${join(primary,(key,k)=>{
    const pending=state.draft[k]-state.points[k];
    return `<div class="attribute">
      <div class="attr-sign">${sign(["sword","wing","staff"][k],27)}</div>
      <div><b>${label(key)}</b><small>${scene.allocated[key]+state.points[k]} spent${pending?` · +${pending} pending`:""}</small></div>
      <strong class="${pending?"positive":""}">${nStat(key,staged)}</strong>
      ${act(`minus:${k}`,sign("minus",16),"adjust",`Undo one point of ${label(key)}`,!pending)}
      ${act(`plus:${k}`,sign("plus",17),"adjust",`Add one point to ${label(key)}`,!snapshot(state.draft).points)}
    </div>`;
  })}</div>`;
}
function applyPoints() {
  const pending=hasDraft();
  return `<div class="commit">
    ${act("undo-points","Undo","outline","Clear pending points",!pending)}
    ${act("apply-points","Apply points","primary","Apply staged points in this preview",!pending)}
  </div>`;
}
function numbers(keys=derived, compact=false) {
  const now=stats(state.build,state.draft);
  const original=hasDraft()?stats():snapshot().base;
  return `<div class="numbers"><div class="columns"><span>${hasDraft()?"Pending changes":"Combat stats"}</span><span>${hasDraft()?"Now":"Base"}</span><span>${hasDraft()?"Change":"Gear"}</span><span>Total</span></div>
  ${join(keys,key=>{
    const x=value(key,now)-value(key,original);
    return `<div class="columns"><span>${label(key)}</span><span>${nStat(key,original)}</span>
      <span class="${Math.abs(x)<.0001?"zero":x>0?"positive":"negative"}">${Math.abs(x)<.0001?"–":summary(x,key,true)}</span><b>${nStat(key,now)}</b></div>`;
  })}</div>`;
}
function namePlate(info=true) {
  return `<div class="name-plate">${portrait()}<div><h2>${scene.hero}</h2>${info?`<span>${hero().name} · Lv ${xp.level}</span>`:""}</div></div>`;
}
function header(d) {
  return `<header class="game-head">${d==="b"?"":d==="a"?namePlate():`<span class="mast">${sign(d==="d"?"star":"book",27)} ${scene.hero}</span>`}
    ${tabs(d)}<div class="purse">${gold(d)}${closer()}</div></header>`;
}
function statSummary() {
  return `<div class="highlights">${join(["max_hp","attack_power","armor"],(key,k)=>
    `<div><span>${sign(["heart","sword","shield"][k],18)} ${label(key)}</span><b>${nStat(key)}</b></div>`)}</div>`;
}
function attributes(withSets=false) {
  return `<div class="allocation">${section("Attributes",pointsLeft())}${pointRows()}${applyPoints()}
    ${withSets?allSets():""}</div>`;
}
function recipeList(d,short=false) {
  return `<div class="recipe-list">${join(Object.values(recipes),r=>{
    const i=items[r.output_item_id], focus=state.recipe===r.id;
    return `<button type="button" data-do="recipe:${r.id}" aria-pressed="${focus}" class="entry ${i.rarity}">
      ${artwork(i.id,d,short?33:44)}<span><b>${i.display_name}</b><small>${pretty(r.profession)} · Lv ${r.required_profession_level}</small></span>${focus?sign("right"):""}</button>`;
  })}</div>`;
}
function ingredientList(d,r) {
  const list=ingredients(r);
  return `<div class="requirements">${section("Materials",`<small>Have / need</small>`)}
    ${join(list,({id,have,need})=>`
      <button type="button" data-do="inspect:${id}" class="ingredient ${have<need?"short":""}">
        ${artwork(id,d,38)}<span>${items[id].display_name}<small>${isInBank(id)?"Bank":"Backpack"}</small></span>
        <b>${have} / ${need}</b>${sign(have<need?"right":"check",17)}</button>`)}
  </div>`;
}
function recipeStatus(r) {
  const needs=ingredients(r).filter(q=>q.have<q.need);
  return `<div class="missing ${needs.length?"":"complete"}">${needs.length?
    join(needs,({id,need,have})=>`<div><b>Missing ${need-have} × ${items[id].display_name}</b><small>${(STUDY.sources[id]||[]).slice(0,2).join(" · ")}</small></div>`):
    `${sign("check")} All materials held`}</div>`;
}
function recipeInfo(d,r,sz) {
  const i=items[r.output_item_id];
  return `<div class="craft-result ${i.rarity}">${itemHeader(i,d,sz)}
    <div class="profession">${pretty(r.profession)} · Lv ${r.required_profession_level} · Makes ${r.output_quantity}</div>
    <div class="yield">${pretty(r.output_bind_policy.type)} · +${fmt(r.profession_xp_gain)} profession XP</div></div>`;
}
function court() {
  const r=recipes[state.recipe],i=items[r.output_item_id];
  const content = state.screen==="craft"?
    `<div class="column recipes">${section("Recipes",`<small>${Object.keys(recipes).length} patterns</small>`)}${recipeList("a")}</div>
     <div class="column parts">${ingredientList("a",r)}${recipeStatus(r)}</div>
     <div class="column result">${recipeInfo("a",r,160)}${divide("forge")}${facts(i,"a")}${act(`inspect:${i.id}`,"Inspect owned copy","primary")}</div>`:
    `<div class="column court-hero">${paperDoll("a")}${xpBar()}${statSummary()}</div>
    ${state.screen==="hero"?
      `<div class="column growth">${attributes(true)}</div>
      <div class="column tally">${section("Hero stats",sign("stats"))}${numbers()}</div>`:
      `<div class="column cargo">${packTabs("a")}${filterBar()}${bagGrid("a")}
        <div class="belt-row"><div><h3>Potion belt</h3><small>${state.solo?"Unlimited":activeBelt().length?"Keys 1 – "+activeBelt().length:"Backpack"}</small></div>${belt("a")}</div></div>
       <div class="column inspect">${inspector("a")}</div>`}`;
  return `<div class="court-window">${["tl","tr","bl","br"].map(k=>`<i class="bracket ${k}"></i>`).join("")}
    ${header("a")}<div class="court-content">${content}</div>
    <div class="engraving"><i></i>${sign("wing",20)} ${safeMode()||"Black Road"} ${sign("wing",20)}<i></i></div></div>`;
}
function wayfinder() {
  const r=recipes[state.recipe],i=items[r.output_item_id];
  const idx=Object.keys(recipes).indexOf(state.recipe);
  const body=state.screen==="hero"?
    `<div class="way-growth">${namePlate()}${xpBar()}${attributes()}${numbers()}${act("worn",`${sign("bag",18)} Inspect equipped gear`,"outline")}</div>`:
    state.screen==="craft"?`<div class="way-craft"><div class="cycle">${act("cycle:-1",sign("left"),"","Previous recipe")}<b>Recipe ${idx+1} / ${Object.keys(recipes).length}</b>${act("cycle:1",sign("right"),"","Next recipe")}</div>
    ${recipeInfo("b",r,62)}${ingredientList("b",r)}${recipeStatus(r)}${act(`inspect:${i.id}`,"Inspect owned copy","primary")}</div>`:
    `<div class="way-storage">${packTabs("b")}${filterBar()}${bagGrid("b")}</div>${inspector("b")}`;
  return `<div class="drawer">${header("b")}${body}</div>`;
}
function indexPage() {
  const {entries,page,pages}=currentPage("c");
  return `<div class="page-heading"><h2>${pretty(state.pack)}</h2>
    <span>${state.pack==="worn"?"Equipped":`${state[state.pack].length} / ${capacity[state.pack]} slots`}</span></div>
    ${packTabs("c")}${filterBar()}
    <div class="ledger">${join(entries,id=>{
      const i=items[id];
      return `<button data-do="pick:${id}" class="entry ${i.rarity}" aria-pressed="${state.item===id}">
        ${artwork(id,"c",49)}<span><b>${i.display_name}</b><small>${slotTitle(i)}${isLocked(i)?" · "+requirements(i):""}</small></span>
        ${isLocked(i)?sign("lock",17):highlights.has(id) && !state.bound.has(id)?sign("star",17):""}
        <strong>${worn(id)?sign("check",18):"×"+qty.get(id)}</strong>${quality(i)}</button>`;
    })}${entries.length?"":`<p>No matching items</p>${act("filter:all","Show all","outline")}`}</div>
    <div class="book-foot">${paging(pages,page)}<small>${state.pack==="worn"?"Equipment":"Personal inventory"}</small></div>`;
}
function journal() {
  const r=recipes[state.recipe];
  const contents= state.screen==="craft"?
    `<div class="page first">${section("Recipe book",`<span>${Object.keys(recipes).length} recipes</span>`)}${recipeList("c",true)}</div>
     <div class="page second">${recipeInfo("c",r,98)}${ingredientList("c",r)}${recipeStatus(r)}
     ${act("inspect:"+r.output_item_id,"Inspect owned copy","primary")}</div>`:
    state.screen==="hero"?
    `<div class="page first"><div class="record">${portrait(true)}<div><h2>${scene.hero}</h2>${hero().name}${xpBar()}</div></div>
      ${attributes()}</div><div class="page second">${section("Hero stats",sign("wing",28))}${numbers()}${allSets()}</div>`:
    `<div class="page first">${indexPage()}</div><div class="page second">${inspector("c")}</div>`;
  return `<div class="journal-window">${header("c")}<div class="book">${contents}</div></div>`;
}
function dial() {
  return `<svg class="dial" viewBox="0 0 460 460" fill="none" stroke="currentColor" aria-hidden="true">
    <circle cx="230" cy="230" r="210" opacity=".45"/><circle cx="230" cy="230" r="195" stroke-dasharray="1 5"/>
    <circle cx="230" cy="230" r="181" opacity=".5"/><circle cx="230" cy="230" r="146" opacity=".45"/>
    <path d="M230 8 452 230 230 452 8 230Z M230 42 392 324H68Z M230 418 68 136H392Z" opacity=".35"/>
    ${join(Array.from({length:24}),(_,n)=>`<g transform="rotate(${n*15} 230 230)"><path d="M230 12V28M226 19 230 13 234 19 230 25Z" ${n%3?"opacity=.38":'fill="currentColor"'} /></g>`)}</svg>`;
}
function orrery(ids,main,mode) {
  return `<div class="orrery">${dial()}<div class="suspended">${main}</div>
    ${join(ids,(id,k)=>{
      const a=k*Math.PI*2/ids.length-Math.PI/2;
      const active=worn(id);
      const action=mode==="outputs"?"output":"inspect";
      return `<div class="satellite ${active?"active":""}" style="--cx:${Math.cos(a)*185}px;--cy:${Math.sin(a)*185}px">
        ${tile(id,"d","star-tile",action,{bare:true})}
        ${active?`<span class="sat-check">${sign("check",14)}</span>`:""}</div>`;
    })}</div>`;
}
function vaultLinks(i) {
  // Each orbit and its text list point to the same objects.
  const usedIn=state.solo?[]:useCases(i);
  if(usedIn.length){
    const ids=usedIn.map(r=>r.output_item_id);
    const list=join(usedIn,r=>act(`recipe:${r.id}`,`${sign("forge",17)} ${items[r.output_item_id].display_name}`));
    return {ids, copy:`<h2>Recipes</h2><div class="family related">${list}</div>`, mode:"outputs"};
  }
  const ids=i.equip_slot?build().worn:order.filter(id=>items[id].kind===i.kind && owned(id)).slice(0,8);
  const name=i.equip_slot?"Equipped gear":i.consumable?"Potions":"In storage";
  const list=join(ids,id=>act(`inspect:${id}`,`${sign(i.id===id?"star":"right",16)} ${items[id].display_name}`,i.id===id?"on":""));
  return {ids, copy:`<h2>${name}</h2><div class="family related">${list}</div>`, mode:"bag"};
}
function vault(d) {
  const i=selected(), tier=getTier(i);
  if(!fitItems().length) return `<div class="planet-body"><div></div>${orrery([],sign("bag",82),"bag")}${inspector(d)}</div>
    <div class="vault">${packTabs(d)}${filterBar()}${bagGrid(d)}</div>`;
  const links=tier?{ids:setItems(i.set_id).filter(owned),mode:"bag"}:vaultLinks(i);
  const related=links.ids;
  return `<div class="planet-body"><div class="constellation">
    <div class="overline">${sign("star",18)} ${tier?"Set progress":slotTitle(i)}</div>
    ${tier?tierList(i.set_id,i.id):links.copy}
    ${tier?`<div class="family">${join(related,id=>`<button class="${worn(id)?"on":""}" data-do="inspect:${id}">${worn(id)?sign("check",16):sign("star",16)} ${items[id].display_name}</button>`)}</div>`:""}
    </div>${orrery(related,artwork(i.id,d,210),links.mode)}${inspector(d)}</div>
    <div class="vault">${packTabs(d)}${filterBar()}${bagGrid(d)}</div>`;
}
function starfall() {
  const r=recipes[state.recipe];
  const i=items[r.output_item_id];
  const body=state.screen==="craft"?
    `<div class="planet-body large"><div class="sky-recipes">${section("Recipes")}${recipeList("d")}</div>
      <div class="sky-result">${orrery(r.ingredients.map(x=>x.item_template_id),artwork(i.id,"d",217),"craft")}
      ${recipeInfo("d",r,0)}</div><div class="sky-need">${ingredientList("d",r)}${recipeStatus(r)}
      ${act("inspect:"+i.id,"Inspect owned copy","primary")}</div></div>`:
    state.screen==="hero"?
    `<div class="planet-body large"><div class="sky-hero"><div class="overline">${sign("star",18)} Level ${xp.level} · ${hero().name}</div><h2>${scene.hero}</h2>
      ${xpBar()}${attributes()}${allSets()}</div>
      <div class="sky-figure">${dial()}${portrait(true)}</div><div class="sky-tally">${section("Hero stats",sign("stats"))}${numbers()}</div></div>`:vault("d");
  return `<div class="sky">${header("d")}${body}</div>`;
}
function field(d) {
  const fight=state.fight;
  const directional=d==="b" && state.screen!=="loot";
  const photo=`field/${state.hero}-${fight?"slam":"clear"}.webp`;
  return `<div class="field ${fight?"danger":""}" style="background-image:url('${imagePath(photo)}')">
    <div class="player-bar">${portrait()}<div><div class="player-name">${scene.hero} <small>Lv ${xp.level}</small></div>
    ${join(["max_hp","max_resource"],(k,n)=>`<div class="vital ${n?hero().resource:"hp"}"><i style="width:${scene.vitals[n]*100}%"></i><b>${label(k)} ${fmt(value(k)*scene.vitals[n])} / ${nStat(k)}</b></div>`)}</div></div>
    ${!directional?`<div class="map"><div class="map-face"><img src="${imagePath(`../../../client-godot/assets/terrain/${scene.zone}/chart.png`)}" alt="${STUDY.zone.name}"><span style="top:${(1+STUDY.zone.boss.z/STUDY.zone.extent)*50}%"></span></div><strong>${STUDY.zone.name}</strong></div>`:""}
    ${state.solo?`<div class="only-run">${safeMode()}</div>`:""}
    <div class="hotbar"><div class="skills">${join(hero().abilities,ability=>`<div title="${ability.display_name}" style="background-image:url('${imagePath(`${codex}abilities/${ability.id}.webp`)}')"><kbd>${ability.slot.toUpperCase()}</kbd></div>`)}</div><i></i>${belt(d)}
    ${act("view:bag",`${sign("bag",24)}<kbd>I</kbd>`,"bag-key","Open inventory")}</div>
  </div>`;
}
function receipt(d,log=false) {
  const {entries,gold,gear}=lootReceipt();
  const i=items[gear], events=lootEvents();
  const title=events.length>1?`${events.length} kills · ${STUDY.zone.name.replace(/^The /,"")}`:events[0].name;
  const mode=state.solo?"Run only": "Personal loot";
  const compact= d==="b"||d==="d";
  const roll=([id,n])=>`<span>${artwork(id,d,compact?24:30)}${compact?"":items[id].display_name} <b>×${n}</b></span>`;
  const currency= `<span class="money">${artwork("@gold",d,compact?21:27)} +${gold}${compact?"":" gold"}</span>`;
  const details=`<div class="rolls">${join(entries,roll)}${currency}</div>`;
  const feature=i?`<div class="find ${i.rarity}"><div class="prize">${artwork(i.id,d)}</div>
    <div>${typeLine(i)}<h2>${i.display_name}</h2>${d==="d"?`<small>${sets[i.set_id]?.display_name||slotTitle(i)}</small>`:""}</div></div>`:"";
  const heading=`<div class="loot-heading">${title}</div>`;
  const foot=`<div class="loot-foot"><span>${mode}</span><b><kbd>I</kbd> ${gear?"Inspect":"Inventory"}</b></div>`;
  const body={
    a:`${heading}${feature}${divide()}${details}${foot}`,
    b:`${feature}${details}${foot}`,
    c:`${heading}${feature}${details}${foot}`,
    d:`${feature}${details}${foot}`,
  }[d];
  const history=log?`<div class="history">${section("Recent loot",act("history",sign("close"),"close","Hide recent loot"))}
    ${join(events.slice().reverse(),event=>`<div class="kill"><div><b>${event.name}</b><span>+${event.gold} gold</span></div>
    ${join(event.items,([id,n])=>`<button type="button" class="event-row" data-do="inspect:${id}" data-tip="${id}" aria-label="Inspect ${clean(items[id].display_name)}">${artwork(id,d,26)}${items[id].display_name} <b>×${n}</b></button>`)}</div>`)}
    <small>${state.solo?"Run only · Items expire when you leave.":"Personal rewards · Only your drops are listed."}</small></div>`:"";
  return `<div class="loot-view ${state.burst?"burst":""} ${state.replay?"playing":""} ${state.received>1?"merging":""}">
    ${state.collapsed || log?"":`<div class="toast" role="status" aria-label="Recent loot">${body}<span class="lifetime"></span></div>`}
    <div class="recent">${history}${act("history",`${sign("book",19)} Recent loot · ${events.length}`,"history-btn")}</div>
  </div>`;
}
function iconBench(d) {
  const i=selected();
  return `<div class="icon-bench ${state.gray?"gray":""}">
    <header>${section("Item icons",`<span>${order.length} items · ${directions[d].name}</span>`)}
    <div class="sizing">${join([24,36,48,64],size=>toggle("scale:"+size,`${size}px`,state.scale===size))}${toggle("gray","Grayscale",state.gray)}</div></header>
    <div class="icon-body"><div class="icon-matrix" style="--size:${state.scale}px">${join(order,id=>{
      const obj=items[id];
      return `<button data-do="pick:${id}" data-tip="${id}" class="${obj.rarity}" aria-pressed="${id===i.id}">
        <span class="swatch">${artwork(id,d,state.scale)}</span>
        <small>${quality(obj)} ${obj.display_name}</small></button>`;
    })}</div><aside class="icon-zoom ${i.rarity}">${itemHeader(i,d,204)}
      <p>${clean(i.description)}</p>
      <div class="strip">${join([24,36,48,64],size=>`<div>${artwork(i.id,d,size)}<small>${size}</small></div>`)}</div>
      ${owned(i.id)?act("inspect:"+i.id,`${sign("bag")} Inspect in inventory`,"primary"):""}</aside></div>
    <div class="quality-key">${join(Object.keys(qualityMark),rarity=>rarityLine({rarity}))}</div>
  </div>`;
}
function breakdown(d) {
  const i=selected(), other=items[getOther(i.id)], target=build().swap[i.id];
  const {pieces,values}=snapshot();
  const itemCard=(item,title)=>`<div>${artwork(item.id,d,67)}<div><small>${title}</small><h3>${item.display_name}</h3>
    <span class="item-contribution">${join(item.stat_modifiers,m=>`<span>${modifiers([m])}</span>`)}</span></div></div>`;
  const change=(key,n)=>Math.abs(n)<.0001?`<span class="zero">–</span>`:
    `<span class="${n>0?"positive":"negative"}">${summary(n,key,true)}</span>`;
  const tiers=Object.values(sets).flatMap(s=>s.tiers.map(t=>{
    const active=which=>!!currentSet(s.id,which)?.active_tiers.includes(t.pieces_required);
    if(active(state.build)===active(target))return "";
    return `<div><b class="${active(target)?"positive":"negative"}">${active(target)?"Gain":"Lose"}</b>
      ${s.display_name} · ${t.pieces_required} pieces <span>${modifiers(t.stat_modifiers)}</span></div>`;
  })).filter(Boolean);
  return `<div class="veil"><div class="breakdown" role="dialog" aria-label="Equipment comparison" aria-modal="true">
    <header><h2>Equipment comparison</h2><small>${hero().name} · Level ${xp.level}</small></header>
    <div class="pair">${itemCard(other,"Equipped")}${sign("arrow",28)}${itemCard(i,"Preview")}</div>
    <div class="tiers">${tiers.join("")||"Active set bonuses stay the same."}</div>
    <div class="figures"><div><span>Hero stat</span><span>Now</span><span>Item swap</span><span>Set bonuses</span><span>After</span><span>Net change</span></div>
      ${join(diffs(i.id),([key,delta])=>{
        const direct=value(key,pieces[target])-value(key,pieces[state.build]);
        return `<div><span>${label(key)}</span><span>${nStat(key)}</span>${change(key,direct)}${change(key,delta-direct)}
          <b>${nStat(key,values[target])}</b>${change(key,delta)}</div>`;
      })}</div>
    <p>Item swap includes the effect of changing attributes. Set bonuses show what changes when active tiers are included.</p>
    <footer><div>${ownership(i)}</div>${act("cancel","Back","outline")}${act("equip",bindsOnEquip(i.id)&&!state.solo?"Review binding":"Equip","primary")}</footer>
  </div></div>`;
}
function modal(d) {
  if(state.modal==="details") return breakdown(d);
  const i=selected();
  const party=binding(i.id)==="party_window";
  return `<div class="veil"><div class="confirm" role="dialog" aria-label="Confirm binding" aria-modal="true">
    ${artwork(i.id,d,86)}<h2>Bind ${i.display_name}?</h2>
    <p>Equipping this item binds it to ${scene.hero}. ${party?"The party trade window ends immediately.":"You will no longer be able to trade it."}</p>
    <div class="item-actions">${act("cancel","Cancel","outline")}${act("equip", "Equip & bind","primary")}</div>
    <small>Local preview · Reset restores this example.</small>
  </div></div>`;
}
function renderStage(d) {
  const {screen}=state;
  if(state.baseline) return `<div class="stage baseline" aria-label="Current Godot window"><img alt="Current Godot ${screen==="loot"?"loot notification":"Character window"}" src="${imagePath(`field/current-${screen==="loot"?"loot":"hero"}.webp`)}"></div>`;
  const fieldVisible=screen!=="icons" && (d!=="d" || screen==="loot");
  const content=screen==="icons"?iconBench(d):screen==="loot"?receipt(d,state.log):({a:court,b:wayfinder,c:journal,d:starfall})[d]();
  return `<div class="stage ${d} ${screen}-mode" data-direction="${d}" aria-label="${directions[d].name} ${screens[screen][0]}">
    ${fieldVisible?field(d):""}${content}${state.modal?modal(d):""}${state.status?`<div class="feedback">${sign("check",18)} ${clean(state.status)}</div>`:""}</div>`;
}
