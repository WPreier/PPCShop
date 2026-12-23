// Co-author: OpenAI Codex. Only with short-lived test database.
const {chromium}=require('playwright-core');
const assert=require('node:assert/strict');
const path=require('node:path');
(async()=>{
 const proxyTest=process.env.SHOPLAB_PORTAL_PROXY==='1';
 const browser=await chromium.launch({channel:'msedge',args:proxyTest?['--host-resolver-rules=MAP shoplab.ppc.at:443 127.0.0.1:19867','--no-proxy-server']:[]});
 try {
 const p=await browser.newPage({locale:'de-AT'});
 const c=await p.context().newCDPSession(p);
 await c.send('WebAuthn.enable');
 await c.send('WebAuthn.addVirtualAuthenticator',{options:{protocol:'ctap2',transport:'usb',
   hasResidentKey:true,hasUserVerification:true,isUserVerified:true,automaticPresenceSimulation:true}});
 let session, draft;
 const legacy=process.env.SHOPLAB_TEST_LEGACY==='1';
 const origin='https://admin.example.test';
 await p.route('**/*',async r=>{
   const req=r.request(),u=new URL(req.url());
   if(u.origin!==origin) return r.abort();
   if(['/', '/admin.js', '/sprachen.js'].includes(u.pathname))return r.fulfill({path:path.join(__dirname,u.pathname==='/'?'index.html':u.pathname.slice(1))});
   if(!u.pathname.startsWith('/api/v1/'))return r.abort();
   const pathApi=u.pathname.slice(4)+u.search;
   const headers={'content-type':'application/json'};
   const browserHeaders=await req.allHeaders();
   for(const name of ['ppc-bestaetigung','x-ppc-admin','x-ppc-remember','cookie','origin','sec-fetch-site']){
     if(browserHeaders[name])headers[name]=browserHeaders[name];
   }
   if(pathApi==='/v1/ich'&&headers.cookie)session=headers.cookie.split('__Host-ppc-admin=')[1].split(';')[0];
   if(pathApi==='/v1/artikel/entwurf')draft=req.postData();
   const res=await fetch('http://127.0.0.1:19865'+pathApi,{method:req.method(),headers,body:req.postData()||undefined,redirect:'error'});
   console.log(u.pathname,res.status);
   const body=await res.text();
   if(pathApi==='/v1/anmeldung/abschluss')assert(!Object.hasOwn(JSON.parse(body),'token'));
   const cookie=res.headers.get('set-cookie');
   await r.fulfill({status:res.status,contentType:'application/json',headers:cookie?{'set-cookie':cookie}:{},body});
 });
 p.setDefaultTimeout(12000);
 const endpoint='http://127.0.0.1:19865/v1/artikel';
 assert.equal((await fetch(endpoint)).status,401);
 await p.goto(origin);
 await p.click('summary');
 await p.fill('#code',process.env.SHOPLAB_PROBE);
 await p.fill('#label','Shoplab');
 await p.click('#setup button');
 await p.getByText('Passkey registriert.',{exact:false}).waitFor();
 await p.fill('#account','probe');
 await p.click('#login button');
 await p.getByText('Testkonto · Stufe 4').waitFor();
 assert.equal(await p.evaluate(()=>localStorage.length+sessionStorage.length),0);
 const cookie=(await p.context().cookies()).find(c=>c.name==='__Host-ppc-admin');
 assert(cookie?.httpOnly&&cookie.secure&&cookie.sameSite==='Strict'&&cookie.expires===-1);
 assert.equal(await p.evaluate(()=>document.cookie),'');
 await p.reload();
 await p.getByText('Testkonto · Stufe 4').waitFor();
 assert.equal((await fetch(endpoint,{headers:{cookie:'__Host-ppc-admin='+session}})).status,401);
 assert.equal((await fetch(endpoint,{headers:{cookie:'__Host-ppc-admin='+session,'x-ppc-admin':'1',origin:'https://other.example.test'}})).status,403);
 await p.click('#catalog');
 await p.getByText(/Noch keine Artikel/).waitFor();
 await p.click('#list');
 await p.getByText('0 Artikel').waitFor();
 await p.click('#session summary');
 await p.setInputFiles('#file',{name:'probe.csv',mimeType:'text/csv',buffer:Buffer.from('artikelnummer;bezeichnung;hersteller;mpn;gtin;einheit;ust_prozent\nEXT-1;Testkabel;Probe;MK22;;Stk;20\n')});
 await p.fill('#number','A-000023');
 await p.fill('#maker','probe');
 await p.fill('#group','kabel');
 await p.fill('#reason','Labortest');
 await p.click('#draft button');
 await p.getByText('Vorschau ohne Buchung').waitFor();
 const headers={authorization:'Bearer '+session,'content-type':'application/json'};
 const list=async()=> (await fetch(endpoint,{headers})).json();
 const post=async data=>(await fetch(endpoint+'/entwurf',{headers,method:'POST',body:JSON.stringify(data)})).status;
 assert.equal((await list()).artikel.length,0);
 const v=JSON.parse(draft);
 assert.equal(await post({...v,speichern:true,csv:v.csv.replace('EXT-1','A001')}),400);
 assert.equal(await post({...v,speichern:true,csv:v.csv+'EXT-2;Doppelt;Probe;MK22;;Stk;20\n'}),400);
 assert.equal(await post({...v,speichern:true,grund:''}),400);
 assert.equal((await list()).artikel.length,0);
 await p.click('#save');
 await p.getByText(/Testkabel · entwurf/).waitFor();
 assert.equal(await post(JSON.parse(draft)),409);
 assert.equal((await list()).artikel.length,1);
 await p.click('#queue');
 await p.getByText('1 Auftrag',{exact:true}).waitFor();
 assert.equal(await p.locator('#jobsList article').count(),1);
 await p.reload();
 await p.getByText('1 Auftrag',{exact:true}).waitFor();
 await p.selectOption('#jobState','failed');
 await p.getByText('Keine passenden Aufträge.').waitFor();
 await p.selectOption('#jobState','all');
 await p.locator('#jobsList article').waitFor();
 if(process.env.SHOPLAB_PROBE_WORKER==='1'){
   for(let i=0;i<12&&!await p.getByText(/lokaler Test · Erledigt/).count();i++){
     await p.waitForTimeout(500);
     await p.click('#refreshJobs');
   }
   await p.getByText(/Artikelentwurf · lokaler Test · Erledigt/).waitFor();
   p.on('dialog',d=>d.accept());
   await p.click('#jobProbe');
   const retry=p.locator('#jobsList article').filter({hasText:'Wiederfreigabe ·'});
   await retry.waitFor();
   async function refreshUntil(text){
     for(let i=0;i<12;i++){
       if((await retry.innerText()).includes(text))return;
       await p.waitForTimeout(500);
       await p.click('#refreshJobs');
     }
     throw Error(text);
   }
   await refreshUntil('Fehlgeschlagen');
   await retry.locator('input').fill('Test: Freigabe nach Korrektur');
   await retry.locator('button').click();
   await refreshUntil('Erledigt');
   assert.match(await retry.innerText(),/Freigaben 1/);
   const mail=endpoint.replace('artikel','jobs/mail-probe');
   for(const body of [{kind:'withdrawal',capture:'yes'},{kind:'paper'},{kind:'invoice',to:'other@example.invalid'}]){
     assert.equal((await fetch(mail,{headers,method:'POST',body:JSON.stringify(body)})).status,400);
   }
   for(const kind of ['invoice','confirmation','correction','withdrawal']){
     await p.selectOption('#mailKind',kind);
     await p.click('#mailProbe');
     await p.waitForSelector('#refreshJobs:enabled');
   }
   for(let i=0;i<100&&await p.getByText('Test ohne Zustellung · sent').count()<4;i++){
     await p.waitForTimeout(950);
     await p.click('#refreshJobs');
     await p.waitForSelector('#refreshJobs:enabled');
   }
   const cards=p.locator('#jobsList article').filter({hasText:'M-Con'});
   assert.equal(await p.getByText('Test ohne Zustellung · sent').count(),4, (await cards.allInnerTexts()).join(' '));
   assert.equal(new Set(await p.getByText(/^Mail SHA-256 [a-f0-9]{64}$/).allTextContents()).size,4);
   assert(await p.locator('#mailCapture').isVisible());
   for(const kind of ['invoice','confirmation','correction','withdrawal']){
     await p.selectOption('#mailKind',kind);
     await p.click('#mailCapture');
     await p.waitForSelector('#refreshJobs:enabled');
   }
   const verified=p.getByText(/Eine Testmail empfangen/);
   for(let i=0;i<50&&await verified.count()<4;i++){
     await p.waitForTimeout(1000);
     await p.click('#refreshJobs');
     await p.waitForSelector('#refreshJobs:enabled');
   }
   assert.equal(await verified.count(),4,(await p.locator('#jobsList article').filter({hasText:'Mailpit'}).allInnerTexts()).join(' '));
   assert.equal(new Set(await p.getByText(/^Anhang SHA-256 [a-f0-9]{64}$/).allTextContents()).size,8);
   const preview=p.locator('#jobsList article').filter({hasText:'Mailpit'});
   const fs=require('node:fs/promises'),crypto=require('node:crypto');
   for(let i=0;i<4;i++){
     const card=preview.nth(i);
     const pending=p.waitForEvent('download');
     await card.getByText('PDF herunterladen').click();
     const file=await pending;
     const bytes=await fs.readFile(await file.path());
     assert.equal(bytes.subarray(0,5).toString(),'%PDF-');
     assert.equal(await card.getByText(/^Anhang SHA-256/).textContent(),'Anhang SHA-256 '+crypto.createHash('sha256').update(bytes).digest('hex'));
   }
   const popup=p.waitForEvent('popup');
   await preview.first().getByText('PDF-Vorschau').click();
   const tab=await popup;
   await tab.waitForURL(/^blob:/,{waitUntil:'commit'});
   await tab.close();
   const url=mail.replace('mail-probe','sample-pdf');
   const body=JSON.stringify({id:crypto.randomUUID()});
   assert.equal((await fetch(url,{headers,method:'POST',body})).status,404);
   assert.equal((await fetch(url,{method:'POST',body})).status,401);
   await p.click('#templates');
   await p.fill('#intro','ShopLab Freigabeprüfung');
   await p.fill('#note','Muster ohne Versand');
   await p.selectOption('#accent','#126659');
   await p.selectOption('#fontSize','11');
   assert.match(await p.locator('.sheet').innerText(),/Freigabeprüfung/);
   const full=p.waitForEvent('popup');
   await p.click('#renderDraft');
   const sample=await full;
   await sample.waitForURL(/^blob:/,{waitUntil:'commit'});await sample.close();
   const sendEdit=async(data,action='release')=>(await fetch(endpoint.replace('artikel','templates/'+action),{headers,method:'POST',body:JSON.stringify(data)})).status;
   const bad={scope:'invoice',base:1,settings:{intro:'',note:'',color:'red',size:10},reason:'test'};
   assert.equal(await sendEdit(bad),403);
   assert.equal(await sendEdit(bad,'preview'),400);
   await p.fill('#editionReason','Test der Freigabe');
   await p.click('#publish');
   await p.getByText('Aktiv in ShopLab · Rechnung · v2').waitFor();
   await p.reload();
   await p.getByText('Aktiv in ShopLab · Rechnung · v2').waitFor();
   assert.equal(await p.inputValue('#intro'),'ShopLab Freigabeprüfung');
   await p.click('#delivery');
   assert.equal(await p.inputValue('#dispatchKind'),'invoice');
   await p.selectOption('#dispatchKind','invoice');
   await p.click('#dispatch');
   await p.getByText('11 Aufträge',{exact:true}).waitFor();
   await p.click('#templates');
   await p.fill('#editionReason','Grundvorlage zurückholen');
   await p.click('#restore1');
   await p.getByText('Aktiv in ShopLab · Rechnung · v3').waitFor();
   assert.equal(await p.inputValue('#intro'),'');
   await p.click('#delivery');
   await p.selectOption('#route','paper');await p.fill('#routeReason','Test Papier');
   await p.click('#setRoute');
   await p.getByText('K-100042 · Papier',{exact:true}).waitFor();
   assert.equal(await sendEdit({scope:'K-100042',settings:'email',base:1,reason:'stale'}),409);
   assert.equal(await p.inputValue('#dispatchKind'),'invoice');
   await p.selectOption('#dispatchKind','invoice');
   await p.click('#dispatch');
   await p.getByText('Druck offen',{exact:true}).waitFor();
   await p.locator('#studio button[id^="print-"]').click();
   await p.getByText(/^Druck bestätigt /).waitFor();
   await p.click('#queue');
   await p.getByText('11 Aufträge',{exact:true}).waitFor();
   for(let i=0;i<20&&await verified.count()<5;i++){
     await p.waitForTimeout(600);await p.click('#refreshJobs');await p.waitForSelector('#refreshJobs:enabled');
   }
   assert.equal(await verified.count(),5);
   assert.equal(await p.getByText(/Revision 2$/).count(),1);
   await p.goto(origin+'/?view=templates&lang=en');
   await p.getByText('Active in ShopLab · Invoice · v3').waitFor();
   await p.setViewportSize({width:390,height:844});await p.click('#theme');
   assert(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
   await p.goto(origin+'/?view=delivery');
   await p.getByText(/^Druck bestätigt /).waitFor();
   p.on('response',r=>{if(r.url().includes('/catalog')&&!r.ok())console.log('catalog',r.status(),new URL(r.url()).pathname);});
   await p.goto(origin+'/?view=manage&lang=en');
   const addMaster=async(kind,name)=>{
     await p.selectOption('#mKind',kind);await p.fill('#mName',name);
     if(kind==='maker')await p.fill('#mCountry','TW');
     if(name==='Mini-PC')await p.fill('#mDefaults','RAM_GB=16');
     if(name==='Fast'){
       await p.check('#mAuto');await p.fill('#mKey','RAM_GB');await p.selectOption('#mMode','min');
       await p.fill('#mValue','8');await p.fill('#mPrice','15,00');await p.check('#mAvailable');
     }
     const response=p.waitForResponse(r=>r.url().endsWith('/catalog/master'));
     await p.click('#mSave');
     const result=await response;assert.equal(result.status(),201);
     const {id}=await result.json();
     await p.locator('#mFeedback').filter({hasText:id}).waitFor();
     return id;
   };
   await addMaster('maker','Asus');
   const mini=await addMaster('group','Mini-PC');
   await addMaster('group','Fast');
   const s1=await addMaster('supplier','Cyberport');
   const s2=await addMaster('supplier','Cyberport');
   assert.notEqual(s1,s2);
   const customer=legacy?await addMaster('customer','ERP-test-42'):null;
   await p.click('#catalog');await p.getByText(/Testkabel · draft/).waitFor();
   await p.goto(origin+'/?view=manage');
   await p.locator('#studio summary').first().click();
   await p.fill('#regSearch','Cyberport');
   assert.equal(await p.locator('#studio details').first().locator('p').count(),2);
   if(legacy){await p.fill('#regSearch',customer);await p.getByText(/ERP-test-42/).waitFor();}
   await p.locator('#studio summary').nth(1).click();
   await p.selectOption('#mKind','group');
   await p.selectOption('#mPrimary',mini);await p.selectOption('#mOther','kabel');
   const usb=await addMaster('group','USB');
   await p.locator('#studio summary').nth(2).click();
   await p.selectOption('#treeChild',mini);await p.selectOption('#treeMain',usb);
   await p.fill('#treeReason','Cycle test');await p.click('#treeSave');
   await p.locator('#treeStatus').filter({hasText:/Zyklus/}).waitFor();
   await p.click('#catalog');await p.getByText(/Testkabel · entwurf/).waitFor();
   await p.click('#editFromList');
   await p.waitForSelector('#createProduct');
   await p.locator('#studio summary').last().click();
   await p.setInputFiles('#pCsv',{name:'test.csv',mimeType:'text/csv',buffer:Buffer.from('number;name;maker;group;mpn;supplier;ek;quantity\nA-123456;"USB; Lab";probe;'+usb+';MK456;'+s1+';10,00;3\n')});
   await p.selectOption('#mapcost','6');await p.click('#pImport');
   await p.selectOption('#pExtra','kabel');
   await p.fill('#pFeatures','CPU=Intel');await p.fill('#pgtin','4043619838691');
   const png=await p.locator('#manage').screenshot();
   await p.setInputFiles('#pImage',{name:'sample.png',mimeType:'image/png',buffer:png});
   await p.waitForSelector('#studio img:visible');
   await p.fill('#pReason','Test import');await p.click('#pSave');
   await p.getByText(/Gespeicherter Bruttopreis.*14,40/).waitFor();
   await p.fill('#pReason','Test publish');await p.check('#external');await p.click('#pPublish');
   await p.getByText(/^A-123456 · Freigegeben · v2/).waitFor();
   await p.waitForTimeout(3000);
   const stale=await fetch(endpoint.replace('artikel','catalog/lock'),{headers,method:'POST',body:JSON.stringify({number:'A-123456',base:1,reason:'stale'})});
   assert.equal(stale.status,409);
   await p.fill('#pReason','Test lock');await p.click('#pLock');
   await p.getByText(/^A-123456 · Gesperrt · v3/).waitFor();
   await p.fill('#pReason','Test archive');await p.click('#pArchive');
   await p.getByText(/^A-123456 · Archiviert · v4/).waitFor();
   await p.click('#pBack');await p.click('#copyA-123456');
   await p.fill('#pReason','Auto SKU');
   await p.fill('#pnumber','A-999999');
   await p.click('#pSave');await p.getByText(/^Konflikt./).waitFor();
   await p.fill('#pnumber','');await p.fill('#pbatch','LOT-1');
   await p.click('#pSave');await p.getByText(/^A-000001 · Entwurf · v1/).waitFor();
   if(process.env.SHOPLAB_PORTAL_TEST==='1'){
     await p.fill('#pReason','Publish order fixture');await p.check('#external');await p.click('#pPublish');
     await p.getByText(/^A-000001 · Freigegeben · v2/).waitFor();
   }
   await p.click('#pBack');await p.click('#copyA-123456');await p.fill('#pReason','Supplier 2');
   await p.selectOption('#psupplier',s2);await p.click('#pSave');await p.getByText(/^A-000002 · Entwurf · v1/).waitFor();
 }
 if(legacy){
 await p.click('#customers');
 await p.click('#cSample');await p.click('#cPreview');
 await p.locator('#cReview').getByText(/EUR 12,00/).first().waitFor();
 await p.waitForSelector('#cApply');
 await p.check('#cMatch');await p.click('#cApply');
 await p.getByText(/^Testbestand abgeglichen/).waitFor();
 await p.click('#cSample');await p.click('#cPreview');
 await p.locator('#cReview').getByText('Bereits übernommen').waitFor();
 assert.equal(await p.locator('#cApply').count(),0);
 await p.goto(origin+'/?view=customers&lang=en');
 await p.getByText('Existing customers · 1').waitFor();
 const sample=require('node:fs').readFileSync(path.join(__dirname,'../../docs/vorlagen/kunden-v1.csv'),'utf8');
 await p.setInputFiles('#cFilecustomers',{name:'sample.csv',mimeType:'text/csv',buffer:Buffer.from(sample.replace('firma;','company;'))});
 await p.selectOption('#cMapcustomers1','1');await p.click('#cPreview');
 await p.getByText(/Possible duplicate/).first().waitFor();
 await p.goto(origin+'/?view=customers');
 await p.getByText('Bestandskunden · 1').waitFor();
 }else{
 await p.click('#customers');
 await p.getByText('Direktkunden · 0').waitFor();
 assert.equal(await p.locator('#cSample').count(),0);
 for(const op of ['preview','apply']){
   const res=await fetch(endpoint.replace('artikel','customers/'+op),{headers,method:'POST',body:'{}'});
   assert([403,404].includes(res.status));
 }
 await p.click('#newDirect');
 for(const [id,value] of Object.entries({dName:'Testkunde',contacts0name:'Max Test',contacts0email:'max@example.invalid',addresses0street:'Testweg 4',addresses0zip:'0123',addresses0city:'Testort',dLimit:'27,22',dEarly:'2',dDays:'15',dWhy:'Test'}))await p.fill('#'+id,value);
 await p.click('#dSave');await p.locator('#dFeedback').filter({hasText:'Skonto'}).waitFor();
 await p.fill('#dDays','7');await p.click('#addaddresses');
 await p.fill('#addresses1street','Testweg 6');await p.fill('#addresses1zip','1120');await p.fill('#addresses1city','Wien');
 await p.click('#addrates');await p.fill('#rates0sku','A-000001');await p.fill('#rates0net','11,34');
 await p.click('#dSave');await p.waitForSelector('#dRelease');
 const id=(await p.locator('#studio h3').first().textContent()).split(' · ')[0];
 assert.match(id,/^k-\d+$/);
 const postDirect=async(op,base)=>(await fetch(endpoint.replace('artikel','customers/'+op),{headers,method:'POST',body:JSON.stringify({id,base,reason:'Test'})})).status;
 assert.equal(await postDirect('release',1),403);
 await p.fill('#dWhy','Lab release');await p.click('#dRelease');
 await p.getByText(/Rechnung freigegeben · v2/).waitFor();
 let shop;
 if(process.env.SHOPLAB_PORTAL_TEST==='1'){
   const invite=async()=>{
     await p.fill('#dWhy','Personal invitation');
     await p.click('#invite-0');
     const value=await p.inputValue('#inviteCode');
     await p.click('#hideCode');
     return value;
   };
   assert.equal(await postDirect('invite',2),403);
   const expired=await invite();
   const site='https://shoplab.ppc.at';
   shop=await browser.newPage({viewport:{width:390,height:820}});
   const dev=await shop.context().newCDPSession(shop);
   await dev.send('WebAuthn.enable');
   await dev.send('WebAuthn.addVirtualAuthenticator',{options:{protocol:'ctap2',transport:'usb',hasResidentKey:true,hasUserVerification:true,isUserVerified:true,automaticPresenceSimulation:true}});
   await shop.route('**/*',async r=>{
     const req=r.request(),u=new URL(req.url());
     if(u.origin!==site)return r.abort();
     if(u.pathname==='/catalog.json')return r.fulfill({json:[{number:'A-000001',name:'USB',group:'USB',gross:1440}]});
     if(['/', '/lab.js','/portal.js'].includes(u.pathname))return r.fulfill({path:path.join(__dirname,'../shoplab',u.pathname==='/'?'index.html':u.pathname.slice(1))});
     if(!u.pathname.startsWith('/account/'))return r.abort();
     if(proxyTest)return r.continue();
     const h=await req.allHeaders();
     const res=await fetch('http://127.0.0.1:19866'+u.pathname.slice(8),{method:'POST',headers:{origin:h.origin,'content-type':h['content-type'],cookie:h.cookie||''},body:req.postData()});
     console.log(u.pathname,res.status);
     const cookie=res.headers.get('set-cookie');
     await r.fulfill({status:res.status,json:await res.json(),headers:cookie?{'set-cookie':cookie}:{}});
   });
   if(proxyTest)shop.on('response',res=>{if(res.url().includes('/account/'))console.log(new URL(res.url()).pathname,res.status());});
   shop.on('pageerror',e=>console.error(e.message));
   await shop.goto(site+'/#account');
   await shop.waitForTimeout(1800);
   const register=async code=>{
     await shop.fill('#personalCode',code);
     await shop.click('#accessCreate');
   };
   await register(expired);
   await shop.waitForSelector('#accessNote:not(:empty)');
   const fresh=await invite();
   await register(fresh);
   await shop.getByText('Max Test',{exact:false}).waitFor();
   assert((await shop.innerText('#person')).includes(id));
   assert(await shop.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
   const token=(await shop.context().cookies()).find(v=>v.name==='__Host-ppc-customer');
   assert(token?.secure&&token.httpOnly&&token.sameSite==='Strict');
   await shop.reload();await shop.getByText(/Max Test/).waitFor();
   await shop.waitForSelector('article strong');
   assert.equal(await shop.locator('article').count(),1);
   assert.match(await shop.innerText('article strong'),/13,61/);
   await shop.click('[data-add]');await shop.click('#cart');
   await shop.selectOption('#shipping','1');
   await shop.click('#review');await shop.waitForSelector('#placeOrder');
   assert.match(await shop.innerText('#body'),/Testweg 6/);
   const checkout=(op,body)=>shop.evaluate(async({op,body})=>{
     const r=await fetch('/account/'+op,{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(body)});
     return r.json();
   },{op,body});
   await shop.waitForTimeout(1500);
   const base={customer:id,billing:0,shipping:1,items:[{sku:'A-000001',qty:1}]};
   const qty=n=>({...base,items:[{sku:'A-000001',qty:n}]});
   assert.equal((await checkout('quote',qty(4))).error,'stock');
   assert.equal((await checkout('quote',qty(3))).error,'credit');
   assert.equal((await checkout('quote',{...base,billing:1})).error,'address');
   assert.equal((await checkout('quote',{...base,items:[...base.items,...base.items]})).error,'stock');
   const {proof}=await checkout('quote',base);
   assert.equal((await checkout('place',{...qty(2),proof,request:require('node:crypto').randomUUID()})).error,'changed');
   const sent=shop.waitForRequest(r=>r.url().endsWith('/account/place'));
   await shop.click('#placeOrder');await shop.waitForSelector('#body h3');
   const payload=(await sent).postDataJSON();
   const replay=await checkout('place',payload);
   assert.equal(replay.receipt.gross,'1361');
   assert((await shop.innerText('#body h3')).includes(replay.receipt.number));
   assert(!/IBAN|Zahlungsziel/.test(await shop.innerText('#body')));
   await shop.click('#close');
   const pair=await Promise.all([1,2].map(()=>checkout('place',{...payload,request:require('node:crypto').randomUUID()})));
   assert.equal(pair.filter(x=>x.error==='credit').length,1);
   assert.equal(pair.filter(x=>x.receipt).length,1);
   await shop.reload();await shop.getByText(/Max Test/).waitFor();
   assert.equal(await shop.locator('#orderHistory details').count(),2);
   assert.match(await shop.innerText('#credit'),/0,00/);
   // Allow the proxy bucket to refill after the deliberate parallel requests.
   await shop.waitForTimeout(5000);
   await shop.click('#accessOut');await shop.waitForSelector('#accessLogin');
   await register(fresh);await shop.waitForSelector('#accessNote:not(:empty)');
   await shop.selectOption('#language','en');
   await shop.click('#accessLogin');await shop.getByText(/Max Test/).waitFor();
   await p.click('#invite-0');await p.getByText(/Passkey bereits vorhanden/).first().waitFor();
 }
 assert.equal(await postDirect('lock',1),409);
 await p.goto(origin+'/?view=customers&lang=en');
 await p.click('#edit-'+id);await p.getByText(/Invoice approved · v2/).waitFor();
 assert.equal(await p.inputValue('#rates0net'),'11.34');
 assert.equal(await p.inputValue('#addresses1city'),'Wien');
 if(shop)assert.equal(await p.locator('#studio p').filter({hasText:/^LAB-/}).count(),2);
 await p.fill('#dWhy','Lock');await p.click('#dLock');await p.getByText(/Locked · v3/).waitFor();
 if(shop){
   await shop.reload();await shop.waitForSelector('#accessLogin:enabled');
   assert.equal(await shop.innerText('#person'),'');
   await shop.click('#accessLogin');await shop.waitForSelector('#accessNote:not(:empty)');
   await shop.close();
 }
 await p.fill('#dName','Updated');await p.fill('#dWhy','Edit');await p.click('#dSave');
 await p.getByText(/Draft · v4/).waitFor();
 await p.goto(origin+'/?view=customers');await p.getByText('Direktkunden · 1').waitFor();
 }
 await p.click('#people');
 await p.getByText(/Shoplab ·/).waitFor();
 assert.equal(await p.locator('#request').count(),0);
 for(const path of ['vorgaenge','konten/probe/sperren','passkeys/test/widerrufen']){
   assert.equal((await fetch(endpoint.replace('artikel',path),{headers,method:'POST',body:'{}'})).status,403);
 }
 await p.click('#logout');
 await p.getByText('Abgemeldet.').waitFor();
 assert.equal((await fetch(endpoint,{headers})).status,401);
 assert.equal((await p.context().cookies()).length,0);
 await p.reload();
 await p.waitForSelector('#login button:enabled');
 assert(await p.locator('#session').isHidden());
 await p.fill('#account','probe');await p.check('#remember');await p.click('#login button');
 await p.waitForSelector('#session:visible');
 const trusted=(await p.context().cookies()).find(c=>c.name==='__Host-ppc-admin');
 assert(trusted?.httpOnly&&trusted.secure&&trusted.sameSite==='Strict'&&Math.abs(trusted.expires-Date.now()/1000-43200)<120);
 await p.reload();await p.waitForSelector('#session:visible');
 await p.click('#logout');await p.waitForSelector('#login button:enabled');
 assert.equal((await p.context().cookies()).length,0);
 console.log('Passkey, Artikel, Warteschlange, Konten und Zugriffsschutz OK');
 } finally {await browser.close();}
})().catch(e=>{console.error(e.message);process.exitCode=1});
