// Package a file:// review and the Wayfinder vector symbols without a server or bundler.
import {readFileSync,writeFileSync,mkdirSync,copyFileSync} from "node:fs";
import {dirname, resolve, extname, basename} from "node:path";
import {fileURLToPath} from "node:url";
import {runInNewContext} from "node:vm";

const from=dirname(fileURLToPath(import.meta.url));
const out=resolve(from,"../../../target/inventory-study");
const read=name=>readFileSync(resolve(from,name),"utf8");
const literal=name=>JSON.stringify(name).replaceAll("<","\\u003c");
const files=new Set(), surfaces=new Set();
const {study,paths,vectors}=runInNewContext(read("catalog.js")+"\n"+read("art.js")+`
  ;({study:STUDY, paths:codex, vectors:Array.from(objectArt.keys(), id=>[id,artwork(id,"b")])})
`);
const iconProject=resolve(out,"icon-check");
const pack=resolve(iconProject,"BlackRoadIcons");
for(const directory of ["sheets","painted","journal","wayfinder"]) mkdirSync(resolve(pack,directory),{recursive:true});
writeFileSync(resolve(iconProject,"project.godot"),'config_version=5\n[application]\nconfig/name="Black Road icon check"\n[rendering]\nrenderer/rendering_method="gl_compatibility"\n');
const keys=study.atlas.flat();
writeFileSync(resolve(pack,"keys.json"),JSON.stringify(keys,null,2)+"\n");
for(const [key,value] of vectors){
  const color=value.match(/--tint:([^"]+)/)[1];
  const vector=value.match(/<svg[\s\S]*<\/svg>/)[0]
    .replace("<svg ", '<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96" ')
    .replaceAll("var(--tint)",color);
  writeFileSync(resolve(pack,"wayfinder",key+".svg"),vector+"\n");
}

for (const [name,prefix] of [["painted","icons"],["journal","ink"]]){
  study.atlas.forEach((names,k)=>{
    const sheet=prefix+(k+1);
    const file=`art/${sheet}.webp`;
    files.add(file);
    copyFileSync(resolve(from,file),resolve(pack,"sheets",sheet+".webp"));
    names.forEach((key,index)=>{
      const rect=study.regions[sheet].rects[index];
      writeFileSync(resolve(pack,name,key+".tres"),`[gd_resource type="AtlasTexture" load_steps=2 format=3]

[ext_resource type="Texture2D" path="../sheets/${sheet}.webp" id="1_atlas"]

[resource]
atlas = ExtResource("1_atlas")
region = Rect2(${rect.join(", ")})
filter_clip = true
`);
    });
  });
}
writeFileSync(resolve(pack,"README.md"),`# Black Road item icons

Copy the BlackRoadIcons folder into a Godot 4 project and let the editor import the sheets and SVGs. Each filename is the item's catalog ID. The three names starting with @ are utility art. Keep the relative folder structure together.

Use painted/<id>.tres for Lion Court and Starfall, journal/<id>.tres for Road Journal or wayfinder/<id>.svg for the two-tone icons. Each resource loads as Texture2D. Use a TextureRect with Expand Mode set to Ignore Size and Stretch Mode set to Keep Aspect Centered. Keep rarity, selection, stack counts, binding and locks in separate controls. Use the item name if a future ID has no art.

These are review assets. Confirm each silhouette at game size before connecting them to the live client.\n`);
files.add(`../../../client-godot/assets/terrain/${study.scene.zone}/chart.png`);
for(const [id,actor] of Object.entries(study.heroes)){
  for (const stance of ["clear","slam"]) files.add(`field/${id}-${stance}.webp`);
  for (const pose of ["hero","hero-portrait"]) files.add(`${paths}${actor.rig}/${pose}.webp`);
  for (const ability of actor.abilities) files.add(`${paths}abilities/${ability.id}.webp`);
}
files.add("field/current-hero.webp");
files.add("field/current-loot.webp");
const variable=name=>"--scenery-"+basename(name,".webp");
let html=read("index.html").replace(/<link rel="stylesheet" href="([^"]+)">/g,(_,name)=>{
  const style=read(name).replace(/url\("([^"]+)"\)/g,(_,file)=>{
    surfaces.add(file);files.add(file);
    return `var(${variable(file)})`;
  });
  return `<style>\n${style}\n</style>`;
});
const binary={};
for(const file of files) binary[file]=[extname(file).slice(1),readFileSync(resolve(from,file)).toString("base64")];
// Reference each image by a short object URL. The atlas only needs decoding once.
const bootstrap=`<script>
window.studyArt={};
for(const [name,[kind,encoded]] of Object.entries(${literal(binary)})){
  const bytes=atob(encoded), data=new Uint8Array(bytes.length);
  for(let k=0;k<bytes.length;k++) data[k]=bytes.charCodeAt(k);
  window.studyArt[name]=URL.createObjectURL(new Blob([data],{type:"image/"+kind}));
}
${[...surfaces].map(key=>`document.documentElement.style.setProperty(${literal(variable(key))}, 'url("'+window.studyArt[${literal(key)}]+'")');`).join("\n")}
</script>`;
html=html.replace(/<script src="([^"]+)"><\/script>/g,(_,name)=>`${name==="catalog.js"?bootstrap:""}\n<script>\n${read(name).replaceAll("</script","<\\/script")}\n</script>`);
const dest=resolve(out,"Black-Road-inventory.html");
writeFileSync(dest,html);
console.log(`${dest} · ${files.size} images, ${vectors.length} vector exports · ${(Buffer.byteLength(html)/1048576).toFixed(1)} MiB`);
