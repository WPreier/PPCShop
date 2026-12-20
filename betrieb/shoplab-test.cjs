// Co-author: OpenAI Codex
const {chromium}=require('playwright-core'),assert=require('node:assert/strict');
const url=process.argv[2]||require('node:url').pathToFileURL(__dirname+'/shoplab/index.html').href;
(async()=>{
 const browser=await chromium.launch({channel:'msedge',args:url==='https://shoplab.ppc.at/'?['--host-resolver-rules=MAP shoplab.ppc.at 82.149.107.70','--no-proxy-server']:[]});
 try{for(const width of [390,1366]){
 const p=await browser.newPage({viewport:{width,height:850}});
 p.setDefaultTimeout(4500);
 const errors=[];p.on('pageerror',e=>errors.push(String(e)));p.on('request',r=>{if(r.method()!=='GET')errors.push(r.method())});
 await p.goto(url);
 assert.equal(await p.locator('article').count(),6);
 assert(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
 await p.fill('#query','zzz');assert.equal(await p.locator('article').count(),0);
 await p.fill('#query','');await p.selectOption('#group','Computer');assert.equal(await p.locator('article').count(),2);
 await p.selectOption('#sort','1');assert.equal(await p.locator('article h2').first().textContent(),'Mini-PC M8');
 await p.fill('#query','L14');await p.click('[data-add]');await p.click('#cart');await p.click('[data-plus]');
 await p.click('#review');assert.match((await p.innerText('#body')).replaceAll('.',''),/1798,00/);
 await p.click('#back');await p.click('[data-minus]');await p.click('#review');await p.click('#finish');
 assert.equal(await p.innerText('#cart'),'Warenkorb (0)');assert.deepEqual(errors,[]);
 await p.click('#close');
 await p.fill('#query','');
 await p.selectOption('#group','');
 const locales=await p.locator('#language option').evaluateAll(nodes=>nodes.map(n=>n.value));
 assert.ok(locales.length>=24);
 for(const locale of locales){
   await p.selectOption('#language',locale);
   await p.click('#mode');
   assert.equal(await p.locator('html').getAttribute('lang'),locale);
   assert.equal(await p.locator('article').count(),6);
   assert.ok(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),locale);
   await p.locator('[data-add]').first().click();await p.click('#cart');await p.click('#review');await p.click('#finish');await p.click('#close');
 }
 assert.deepEqual(errors,[]);
 console.log(width,'OK',url);await p.close();
 }}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
