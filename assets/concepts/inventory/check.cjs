// Optional development check. The review itself has no runtime dependencies.
const {chromium}=require("playwright");
const {resolve}=require("node:path");
const {pathToFileURL}=require("node:url");
const {mkdirSync,writeFileSync}=require("node:fs");
const assert=require("node:assert/strict");
const output=resolve(__dirname,"../../../target/inventory-study");
const local=pathToFileURL(resolve(__dirname,"index.html")).href;
const packed=pathToFileURL(resolve(output,"Black-Road-inventory.html")).href;

async function exercise(page) {
  const click=action=>page.locator(`[data-do="${action}"]:visible`).last().click({timeout:3000});
  const run=expression=>page.evaluate(expression);
  const {prize, potion, drop, directions, builds, recipes, snapshots}=await run(()=>({
    prize,potion:STUDY.belt[0],drop:drop.items[0][0],directions:Object.keys(directions),
    builds:builds.length,recipes:Object.keys(recipes).length,
    snapshots:Object.values(heroes).reduce((n,h)=>n+Object.keys(h.sheets).length*builds.length,0)
  }));
  console.log("Fixture", {builds,recipes,snapshots});
  assert.equal(await run(()=>order.length===Object.keys(items).length&&order.every(id=>qty.has(id)&&objectArt.has(id))),true);
  for(const d of directions){
    await click("dir:"+d);
    await click("view:bag");
    await click("reset");
    await click("comparison:item");
    assert.equal(await run(()=>state.comparison),"item");
    await click("comparison:total");
    await click("details");
    assert.equal(await run(()=>document.activeElement.dataset.do),"cancel");
    assert.equal(await run(()=>document.querySelectorAll(".breakdown .figures>div").length),8);
    await page.keyboard.press("Tab");
    assert.equal(await run(()=>document.activeElement.dataset.do),"equip");
    await page.keyboard.press("Escape");
    assert.equal(await run(()=>document.activeElement.dataset.do),"details");
    await click("equip");
    assert.equal(await run(()=>state.modal),"equip");
    await click("cancel");
    assert.equal(await run(()=>state.build),0);
    await click("equip");
    await click("equip");
    assert.deepEqual(await run(()=>[worn(prize),binding(prize),setCount(selected().set_id)]),[true,"soulbound",4]);
    await click("view:hero");
    await click("plus:1");
    assert.equal(await run(()=>document.querySelector(".numbers").textContent.includes("+0.004")),true);
    await click("undo-points");
    await click("plus:0");await click("plus:1");await click("plus:2");
    assert.ok(await run(()=>[...document.querySelectorAll('[data-do^="plus:"]')].every(el=>el.disabled)));
    await click("apply-points");
    assert.deepEqual(await run(()=>[snapshot().points,...state.points]),[0,1,1,1]);
    await click("reset");
    await click("view:bag");
    await click("filter:potion");
    await click("pick:"+potion);
    await click("move");
    assert.ok(await run(()=>!activeBelt().includes(STUDY.belt[0])));
    await click("pack:bank");
    await click("filter:potion");
    await click("move");
    assert.ok(await run(()=>activeBelt().includes(STUDY.belt[0])));
    await click("filter:potion");
    assert.equal(await page.locator(".no-choice").count(),1);
    await click("pack:backpack");
    await click("view:icons");
    await click("scale:24");await click("gray");
    await click("pick:"+prize);
    await click("inspect:"+prize);
    await click("move");
    await click("pack:bank");
    await click("filter:gear");
    if(d==="c") await click("page:1");
    await click("pick:"+prize);
    await click("equip");await click("equip");
    assert.ok(await run(()=>worn(prize) && isInBank(scene.worn.find(id=>!worn(id)))));
    await click("view:craft");
    assert.equal(await page.locator(".ingredient").count(),6);
    assert.equal(await page.locator(".ingredient.short").count(),1);
    await page.locator(".ingredient.short").click();
    assert.ok(await run(()=>state.screen==="bag"&&isInBank(state.item)));
    await click("solo");
    assert.equal(await page.locator('[data-do="pack:bank"],[data-do="view:craft"],[data-do="move"]').count(),0);
    await click("equip");
    assert.ok(await run(()=>!state.modal&&worn(prize)));
    await click("solo");
    await click("view:loot");
    await click("burst");await click("fight");await click("history");
    assert.equal(await page.locator(".history .kill").count(),4);
    await page.locator(`.history [data-do="inspect:${drop}"]`).first().click();
    assert.equal(await run(()=>state.item),drop);
    await page.keyboard.press("l");await page.keyboard.press("i");
    assert.equal(await run(()=>state.item),prize);
    await click("current");
    assert.equal(await page.locator(".baseline img").count(),1);
    await click("current");
    await click("compare");
    assert.equal(await page.locator(".stage").count(),4);
    await page.locator(`.enlarge[data-do="dir:${d}"]`).click();
    await click("reset");
  }
  await click("view:loot");
  await click("burst");await click("fight");await click("replay");
  assert.equal(await run(()=>state.received),1);
  await page.waitForFunction(()=>state.received===4);
  assert.equal(await run(()=>lootReceipt().gold),104);
  await page.waitForSelector(".toast",{state:"detached",timeout:8000});
  await click("history");
  assert.equal(await page.locator(".kill").count(),4);
  await page.locator(".history-btn").click();
  assert.equal(await page.locator(".toast").count(),0);
  await click("replay");await click("replay");
  assert.equal(await run(()=>state.replay),false);
  console.log("Inventory, comparison, binding, points, storage, solo, recipes, log and timed burst passed");
}

async function viewportChecks(page){
  for(const width of [320,360,390,412,570,640,768,880,1024,1280,1440,1920]){
    await page.setViewportSize({width,height:Math.max(700,Math.round(width*9/16))});
    const ok=await page.evaluate(()=>{
      for(const view of Object.keys(screens)){
        dispatch("view:"+view);
        if(document.documentElement.scrollWidth>innerWidth) return false;
        dispatch("compare");
        if(document.documentElement.scrollWidth>innerWidth) return false;
        dispatch("compare");
      }
      return true;
    });
    assert.ok(ok,`Review width ${width}`);
  }
  console.log("All five screens in focus and comparison modes fit 12 viewport widths");
}

// Exercise the extreme cases at the reference resolution. Overflow inside the
// scrollable recipe list is intentional. Menu diamonds also overhang their tabs.
async function sweep(page){
  await page.setViewportSize({width:1600,height:1120});
  const style=await page.addStyleTag({content:"#desk{max-width:1440px!important}*{transition:none!important}"});
  const result=await page.evaluate(()=>{
    const failures=[];
    let cases=0;
    const check=key=>{
      cases++;
      render();
      const stage=desk.querySelector(".stage");
      const box=stage.getBoundingClientRect();
      const flag=(el,why)=>failures.push(`${state.dir} ${state.screen} ${key} ${el.className||el.tagName} ${why}`);
      const groups=".court-content,.column,.inspector,.drawer,.page,.grid-wrap,.figure,.icon-body,.icon-bench,.icon-zoom,.book,.sky-need,.sky-recipes,.sky-hero,.tally,.way-craft,.attribute,.stat-line,.columns,.missing,.family,.rolls,.set-note,.entry,.craft-result,.qty,.confirm,.named-cell,.breakdown,.icon-matrix small,.icon-matrix,.way-growth,.toast,.history";
      for(const el of stage.querySelectorAll(groups)){
        if(el.clientWidth && el.scrollWidth>el.clientWidth+1)flag(el,`width +${el.scrollWidth-el.clientWidth}`);
        if(el.clientHeight && el.scrollHeight>el.clientHeight+1)flag(el,`height +${el.scrollHeight-el.clientHeight}`);
      }
      for(const el of stage.querySelectorAll(".item-actions,.commit,.pager,.attribute,.tier-list,.numbers,.recipe-list,.primary,.outline,.toast,.history,.breakdown,.quality-key,.bag-foot,.book-foot,.icon-zoom")){
        const b=el.getBoundingClientRect();
        if(b.width && Math.max(box.left-b.left,b.right-box.right,box.top-b.top,b.bottom-box.bottom)>1)flag(el,"out of frame");
        if(el.matches(".toast,.history") && b.right-box.left>310 && b.left-box.left<960)flag(el,"covers center");
      }
    };
    for(const dir in directions){
      state=initial();choose(dir);
      for(const id of order){
        openItem(id,true);syncPage();check(id);
        if(possible(id)){state.comparison="item";check(id+" facts");}
      }
      show("hero");
      for(const hero in heroes){
        state.hero=hero;
        for(const draft of [[0,0,0],[1,1,1],[3,0,0]]){
          state.draft=draft;check(`${hero} ${draft}`);
        }
      }
      state.hero=scene.class;show("craft");
      for(const id in recipes){state.recipe=id;check(id);}
      show("icons");state.scale=64;
      for(const id of order){state.item=id;check(id);}
      for(const solo of [false,true]){
        changeMode(solo);show("loot");state.fight=true;state.burst=true;
        for(let count=1;count<=STUDY.crowd.length+1;count++){
          state.received=count;
          for(const log of [false,true]){state.log=log;check(`${count} events`);}
        }
      }
      state=initial();choose(dir);
      for(const [k,configuration] of builds.entries()){
        state.build=k;
        state.backpack=order.filter(id=>!worn(id)&&!isInBank(id));
        for(const id in configuration.swap){
          openItem(id,true);syncPage();check(`${k} ${id}`);
          if(k<4){state.modal="details";check(`${k} ${id} details`);state.modal="";}
        }
      }
    }
    state=initial();render();
    return {failures,cases};
  });
  await style.evaluate(node=>node.remove());
  assert.deepEqual(result.failures.slice(0,12),[]);
  console.log(`${result.cases} layout cases passed`);
}

async function capture(page){
  const frames=resolve(output,"frames");
  mkdirSync(frames,{recursive:true});
  mkdirSync(resolve(__dirname,"views"),{recursive:true});
  await page.setViewportSize({width:1440,height:900});
  await page.addStyleTag({content:`#controls,#notes,#tooltip{display:none!important}#review{padding:0!important}
    #desk{max-width:1440px!important}.frame{border-radius:0;box-shadow:none}*{transition:none!important;animation:none!important}`});
  const cdp=await page.context().newCDPSession(page);
  await page.mouse.move(1,1);
  for(const d of ["a","b","c","d"]){
    for(const screen of ["bag","hero","loot","craft","icons","details"]){
      const title=await page.evaluate(([d,screen])=>{
        state=initial();choose(d);show(screen==="details"?"bag":screen);
        if(screen==="loot"){state.fight=true;state.burst=true;}
        if(screen==="details")state.modal="details";
        render();document.activeElement.blur();
        return directions[d].name.toLowerCase().replaceAll(" ","-");
      },[d,screen]);
      await page.evaluate(async()=>{
        await document.fonts.ready;
        await Promise.all([...document.images].map(i=>i.decode()));
        await new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(done)));
      });
      const {data}=await cdp.send("Page.captureScreenshot",{format:"webp",quality:93});
      writeFileSync(resolve(frames,`${d}-${screen}.webp`),data,"base64");
      if(screen==="bag")writeFileSync(resolve(__dirname,`views/${title}.webp`),data,"base64");
    }
  }
  console.log("Captured 24 views at 1440 × 900");
}

(async()=>{
  const errors=[];
  const browser=await chromium.launch({executablePath:process.env.CHROME_BIN||undefined});
  try{
    const page=await browser.newPage({viewport:{width:1512,height:1080},reducedMotion:"reduce"});
    page.on("pageerror",err=>errors.push(err.message));
    page.on("requestfailed",r=>errors.push(r.url().slice(0,180)+" "+r.failure()?.errorText));
    page.on("console",m=>{if(m.type()==="error")errors.push(m.text().slice(0,180));});
    await page.goto(local);
    if(!process.argv.includes("--capture-only")){
      await exercise(page);
      await viewportChecks(page);
      if(process.argv.includes("--sweep"))await sweep(page);
      await page.waitForLoadState("networkidle");
      await page.goto(packed);
      assert.equal(await page.evaluate(async()=>{
        const urls=Object.values(window.studyArt);
        await Promise.all(urls.map(async src=>{const img=new Image();img.src=src;await img.decode();}));
        for(const id of Object.keys(heroes)){
          state.hero=id;render();
          await Promise.all([...document.images].map(img=>img.decode()));
          await new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(done)));
        }
        return performance.getEntriesByType("resource").every(r=>r.name.startsWith("blob:"));
      }),true,"portable review must be independent of local and network files");
      await page.waitForLoadState("networkidle");
      if(process.argv.includes("--capture"))await page.goto(local);
    }
    if(process.argv.includes("--capture")||process.argv.includes("--capture-only"))await capture(page);
    assert.deepEqual(errors,[]);
    console.log("Review checks passed");
  }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1});
