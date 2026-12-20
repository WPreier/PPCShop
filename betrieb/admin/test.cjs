// Co-Autor: OpenAI Codex. Nur mit kurzlebiger Testdatenbank.
const {chromium}=require('playwright-core');
const assert=require('node:assert/strict');
const path=require('node:path');
(async()=>{
 const browser=await chromium.launch({channel:'msedge'});
 try {
 const p=await browser.newPage();
 const c=await p.context().newCDPSession(p);
 await c.send('WebAuthn.enable');
 await c.send('WebAuthn.addVirtualAuthenticator',{options:{protocol:'ctap2',transport:'usb',
   hasResidentKey:true,hasUserVerification:true,isUserVerified:true,automaticPresenceSimulation:true}});
 const origin='https://admin.example.test';
 await p.route('**/*',async r=>{
   const req=r.request(),u=new URL(req.url());
   if(u.origin!==origin) return r.abort();
   if(['/', '/admin.js'].includes(u.pathname))return r.fulfill({path:path.join(__dirname,u.pathname==='/'?'index.html':'admin.js')});
   if(!u.pathname.startsWith('/v1/'))return r.abort();
   const headers={'content-type':'application/json'};
   if(req.headers().authorization)headers.authorization=req.headers().authorization;
   const res=await fetch('http://127.0.0.1:19865'+u.pathname,{method:req.method(),headers,body:req.postData()||undefined,redirect:'error'});
   console.log(u.pathname,res.status);
   await r.fulfill({status:res.status,contentType:'application/json',body:await res.text()});
 });
 p.setDefaultTimeout(5000);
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
 await p.click('#logout');
 await p.getByText('Abgemeldet.').waitFor();
 console.log('Passkey OK');
 } finally {await browser.close();}
})().catch(e=>{console.error(e.message);process.exitCode=1});
