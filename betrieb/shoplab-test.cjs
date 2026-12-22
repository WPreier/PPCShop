// Co-author: OpenAI Codex
const {chromium}=require('playwright-core'),assert=require('node:assert/strict');
const url=process.argv[2]||require('node:url').pathToFileURL(__dirname+'/shoplab/index.html').href;
(async()=>{
 const browser=await chromium.launch({channel:'msedge',args:url==='https://shoplab.ppc.at/'?['--host-resolver-rules=MAP shoplab.ppc.at 82.149.107.70','--no-proxy-server']:[]});
 try{for(const width of [390,1366]){
 const p=await browser.newPage({viewport:{width,height:850},locale:'de-AT'});
 p.setDefaultTimeout(4500);
 const errors=[];p.on('pageerror',e=>errors.push(String(e)));p.on('request',r=>{if(r.method()!=='GET'&&!r.url().endsWith('/account/me'))errors.push(r.method())});
 // Keep fixture tests deterministic even when the real catalog grows.
 if(!url.startsWith('file:')){
   const live=await p.goto(new URL('/catalog.json',url).href);
   assert.equal(live.status(),200);
   for(const item of await live.json())assert.deepEqual(Object.keys(item).sort(),['description','features','gross','group','groups','image','maker','name','number','specs','variant']);
 }
 await p.route('**/catalog.json',r=>r.fulfill({json:[]}));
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
   assert.ok((await p.textContent('#accountLabel')).length>0);
   assert.ok((await p.textContent('#accessLogin')).length>0);
   await p.click('#mode');
   assert.equal(await p.locator('html').getAttribute('lang'),locale);
   assert.equal(new URL(p.url()).searchParams.get('lang'),locale);
   if(locale!=='de')assert.doesNotMatch(await p.innerText('body'),/Warenkorb|Zubehör|Empfohlen|undefined/,locale);
   assert.equal(await p.locator('article').count(),6);
   assert.ok(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),locale);
   await p.locator('[data-add]').first().click();await p.click('#cart');await p.click('#review');await p.click('#finish');await p.click('#close');
 }
 assert.deepEqual(errors,[]);
 await p.unroute('**/catalog.json');
 await p.route('https://store.example.test/**',r=>{
   const path=new URL(r.request().url()).pathname;
   if(path==='/account/me')return r.fulfill({json:{person:null}});
   if(path==='/catalog.json')return r.fulfill({json:[{name:'<b>USB</b>',number:'A-123456',maker:'Lab',group:'USB',groups:['USB','Test'],features:{RAM_GB:'16'},description:'<i>spec</i>',variant:'Red',specs:'2 m',gross:1440,image:''}]});
   if(!['/','/sprachen.js','/lab.js','/portal.js'].includes(path))return r.abort();
   return r.fulfill({path:__dirname+'/shoplab/'+(path==='/'?'index.html':path.slice(1))});
 });
 await p.goto('https://store.example.test/?sku=A-123456');
 await p.waitForSelector('[data-sheet]');await p.selectOption('#group','Test');await p.selectOption('#facets','RAM_GB = 16');
 assert.equal(await p.locator('article').count(),1);
 assert.equal(await p.locator('article b, article i').count(),0);
 await p.selectOption('#language','en');
 await p.click('[data-add]');await p.click('#cart');
 assert.equal(await p.locator('#body .item span b').count(),0);
 assert.match(await p.innerText('#body'),/14[.,]40/);
 assert.deepEqual(errors,[]);
 console.log(width,'OK',url);await p.close();
 }}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
