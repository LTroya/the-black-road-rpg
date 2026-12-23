// This preview can run over file://. Everything here is a local view over baked snapshots.
const {scene, heroes, fields, items, sets, slots, builds, xp, capacity, recipes, drop} = STUDY;
const order = STUDY.atlas.flat().filter(id => items[id]);
const highlights = new Map(drop.items);
const prize = drop.items.map(([id]) => id).find(id => items[id].equip_slot);
const qty = new Map([...scene.backpack, ...scene.bank, ...scene.worn.map(id => [id,1])]);
const primary = ["strength", "agility", "intelligence"];
const derived = ["max_hp", "max_resource", "attack_power", "armor", "spell_power", "healing_power",
  "magic_resist", "crit_chance", "block_chance", "move_speed", "attack_speed","block_value"];
const labels = {max_hp: "Health", max_resource: "Resource", crit_chance: "Crit chance",
  ring1: "Left ring", ring2: "Right ring", offhand: "Off hand", magic_resist: "Magic resist"};
const screens = {
  bag: ["Inventory", "bag"], hero: ["Hero stats","hero"], loot: ["Loot","star"],
  craft: ["Crafting","forge"], icons: ["Icons","items"],
};
const directions = {
  a: {name:"Lion Court", focus:"Dress the hero", text:"See the hero, all eight slots and the backpack together. Select a piece to compare the complete build before it binds.", trade:"The centered window hides the fight. Use it during a break."},
  b: {name:"Wayfinder", focus:"Stay in the fight", text:"Keep the middle of the field clear. A narrow drawer puts the newest drops, their requirements and the swap in reach.", trade:"Fine differences between items rely on names. The small symbols favor recognition at speed."},
  c: {name:"Road Journal", focus:"Read the details", text:"Names and stack counts stay visible beside an illustrated page. Move between entries to check sources, recipes and binding.", trade:"Turning pages takes longer than scanning a full grid. Best for planned decisions."},
  d: {name:"Starfall", focus:"Build a set", text:"See the selected piece beside its set, and follow the next tier across the stars. The lower strip holds the rest of the bag.", trade:"A larger stage gives each item presence. It takes more input to inspect unrelated materials."},
};
const filters = {all:"All", gear:"Gear", supply:"Materials", potion:"Potions"};
const initial = () => ({
  dir:"a", screen:"bag", compare:false, baseline:false, zoom:false, solo:false, hero:scene.class, item:prize,
  build:0, pack:"backpack", filter:"all", page:0, bank:scene.bank.map(([id])=>id),
  backpack:scene.backpack.map(([id])=>id), bound:new Set(scene.worn), recipe:scene.recipe,
  points:[0,0,0], draft:[0,0,0], modal:"", burst:false, replay:false, collapsed:false,
  scale:48, gray:false, fight:false, received:0, status:"", log:false, comparison:"total",
});
let state = initial();
const selected = () => items[state.item];
const hero = () => heroes[state.hero];
const build = () => builds[state.build];
const worn = id => build().worn.includes(id);
const possible = id => build().swap[id] !== undefined;
const snapshot = (p=state.points) => hero().sheets[p.join(",")];
const stats = (which=state.build, p=state.points) => snapshot(p).values[which];
const value = (key, vector=stats()) => vector[fields.indexOf(key)];
const hasDraft = () => String(state.points) !== String(state.draft);
const isInBank = id => state.bank.includes(id);
const equippedSlot = id => worn(id) ? slots[build().worn.indexOf(id)] : items[id].equip_slot;
const getOther = id => possible(id) ? build().worn.find(x => !builds[build().swap[id]].worn.includes(x)) : null;
const currentSet = (id, variant=state.build) => builds[variant].sets.find(s=>s.set_id===id);
const setCount = (id, variant) => currentSet(id,variant)?.pieces_equipped || 0;
const setLimit = id => sets[id].tiers.at(-1).pieces_required;
const setItems = id => order.filter(t => items[t].set_id===id);
const pretty = text => (text || "").replaceAll("_"," ").replace(/^./, ch=>ch.toUpperCase());
const clean = text => String(text).replaceAll("&","&amp;").replaceAll("<","&lt;").replaceAll(">","&gt;").replaceAll('"',"&quot;");
const label = key => key === "max_resource" ? pretty(hero().resource) : labels[key] || pretty(key);
const fmt = (num, places=0) => num.toLocaleString("en-US",{maximumFractionDigits:places});
const signed = (v,places=2) => (v>0?"+":v<0?"−":"") + fmt(Math.abs(v),places);
const summary = (x, key, isDelta=false) => {
  const pct = key.endsWith("_chance");
  const n = x*(pct?100:1);
  const places = key==="attack_speed" ? 3 : 2;
  return (isDelta ? signed(n, places) : fmt(n,places)) + (pct?"%":"");
};
const nStat = (key, vector=stats())=>summary(value(key, vector), key);
const modifier = m => (m.op==="percent_add" || m.stat.endsWith("_chance")) ? signed(m.value*100)+"%" : signed(m.value);
const modifiers = list => list.map(m=>`${modifier(m)} ${label(m.stat).toLowerCase()}`).join(" · ");
const slotTitle = i => !worn(i.id) && ["ring1","ring2"].includes(i.equip_slot) ? "Ring" : label(equippedSlot(i.id) || i.kind);
const price = () => state.solo ? "Run only" : fmt(scene.gold);
const binding = id => STUDY.bindings[id][state.bound.has(id)?"after":"held"];
const bindsOnEquip = id => binding(id)!==STUDY.bindings[id].after;
const activeBelt = () => STUDY.belt.filter(id => state.solo || state.backpack.includes(id));
function bindText(i, short=false) {
  if (state.solo) return "Only for this run";
  if (binding(i.id)==="soulbound") return "Soulbound";
  if (binding(i.id)==="party_window") {
    return `Party trade · ${i.bind_policy.window_secs/60} min${!short && i.equip_slot ? " · Binds on equip" : ""}`;
  }
  return bindsOnEquip(i.id) ? "Binds on equip" : "Unbound";
}
function requirements(i) {
  const req=i.requirements;
  return [["level",req.min_level],...primary.map(k=>[k,req["min_"+k]])]
    .filter(([k,v])=>v>(k==="level"?1:0))
    .map(([k,v])=>k==="level"?`Level ${v}`:`${v} ${label(k)}`).join(" · ");
}
function fitItems() {
  if(state.pack==="worn") return build().worn;
  return state[state.pack].filter(id=>{
    const kind=items[id].kind;
    return state.filter==="all" || (state.filter==="gear" && kind==="equipment")
      || (state.filter==="potion" && kind==="consumable")
      || (state.filter==="supply" && kind!=="consumable" && kind!=="equipment");
  });
}
const owned = id => worn(id) || isInBank(id) || state.backpack.includes(id);
function chosenBox(id) {
  return worn(id) ? "worn" : isInBank(id) ? "bank" : "backpack";
}
function openItem(id, reveal=false) {
  if (!items[id] || (reveal && !owned(id))) return;
  if(state.item!==id) state.comparison="total";
  state.item=id;
  if (reveal) {
    state.baseline=false;
    state.log=false;
    state.screen="bag";
    state.filter="all";
    state.pack=chosenBox(id);
    if(state.pack==="worn" && state.dir==="a") state.pack="backpack";
    state.page=0;
  }
}
function visibleGroup(name) {
  state.pack=name;
  state.filter="all";
  state.page=0;
  const group=fitItems();
  if (group.length && !group.includes(state.item)) openItem(group[0]);
}

// Only transition to states that were validated and baked by rpg-core.
function equip() {
  const id = state.item, alternate=build().swap[id], old=getOther(id);
  if (alternate===undefined || !owned(id) || worn(id)) return;
  if (!state.solo && bindsOnEquip(id) && state.modal!=="equip") {
    state.modal="equip";
    return;
  }
  const storage=state[chosenBox(id)];
  storage[storage.indexOf(id)] = old;
  state.build=alternate;
  state.bound.add(id);
  if(state.dir!=="a"){
    state.pack="worn";
    state.filter="all";
    syncPage();
  }
  state.modal="";
  tell(`Equipped ${items[id].display_name}`);
}
function moveStack() {
  const id = state.item;
  if (state.solo || worn(id) || !owned(id)) return;
  const from = chosenBox(id);
  const target = from==="bank"?"backpack":"bank";
  if (state[target].length>=capacity[target]) return;
  state[from].splice(state[from].indexOf(id),1);
  state[target].push(id);
  tell(`${items[id].display_name} moved to ${target}`);
  visibleGroup(from);
}
function adjust(index, amount) {
  const next=state.draft.slice();
  next[index]+=amount;
  if (next[index]<state.points[index] || !snapshot(next)) return;
  state.draft=next;
}
function changeMode(solo) {
  // Different persistence models have separate initial fixtures.
  if (solo===state.solo) return;
  const {dir,screen,hero:choice,compare,zoom,scale,gray,fight,burst}=state;
  state={...initial(),dir,screen:solo && screen==="craft"?"bag":screen,hero:choice,compare,zoom,scale,gray,solo,fight,burst};
  if (solo) state.bank=[];
}
function diffs(id) {
  if(!possible(id)) return [];
  const next=stats(build().swap[id]);
  return ["attack_power","armor","spell_power","max_hp","max_resource","healing_power","magic_resist",
    "crit_chance","block_chance","move_speed","attack_speed","block_value",...primary]
    .map(key=>[key,value(key,next)-value(key)]).filter(([,n])=>Math.abs(n)>.0001);
}
function ingredients(recipe) {
  return recipe.ingredients.map(({item_template_id:id,quantity:need})=>({
    id, need, have:state.backpack.includes(id)||isInBank(id)?qty.get(id):0,
  }));
}
function lootEvents() {
  const queue=state.burst?[...STUDY.crowd,drop]:[drop];
  return state.received ? queue.slice(0,state.received) : queue;
}
function lootReceipt() {
  const totals=new Map();
  let gold=0;
  for(const event of lootEvents()){
    gold+=event.gold;
    for (const [id,n] of event.items) totals.set(id,(totals.get(id)||0)+n);
  }
  const gear = Array.from(totals.keys()).reverse().find(id => items[id].equip_slot);
  if (gear) totals.delete(gear);
  return {gold, gear, entries:[...totals]};
}
