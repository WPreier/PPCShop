// Co-Autor: OpenAI Codex
'use strict';
(() => {
 const el = id => document.getElementById(id);
 let token;
 const enc = bytes => btoa(Array.from(new Uint8Array(bytes), x => String.fromCharCode(x)).join(''))
   .replaceAll('+','-').replaceAll('/','_').replace(/=+$/,'');
 async function api(path, body) {
   const headers = {'Content-Type':'application/json'};
   if (token) headers.Authorization = 'Bearer ' + token;
   const response = await fetch('/api/v1/'+path,{method:body?'POST':'GET',headers,
     body:JSON.stringify(body),cache:'no-store',credentials:'omit',mode:'same-origin',
     redirect:'error',signal:AbortSignal.timeout(15000)});
   if (!response.ok) {
     const err=new Error('API');err.status=response.status;throw err;
   }
   return response.status===204?{}:response.json();
 }
 async function run(fn) {
   const buttons = document.querySelectorAll('button');
   buttons.forEach(b=>b.disabled=true);
   el('status').textContent='Bitte warten …';
   try {await fn();}
   catch (e) {
     el('status').textContent=(!el('users').hidden&&token||!el('review').hidden||!token)?({400:'Bitte Eingaben prüfen.',403:'Keine Berechtigung.',401:'Zugang oder Bestätigung ungültig.',409:'Konto oder Vorgangsstatus prüfen.',410:'Frist abgelaufen.'}[e.status]||'Passkey-Vorgang abgebrochen oder Verbindung fehlgeschlagen.'):e.status===409?'Konflikt. Artikelnummer, GTIN und Herstellernummer prüfen.':
       e.status===400?'Eingabe prüfen. Eine gültige CSV-Zeile, passende Stammdaten und Grund erforderlich.':
       e.status===403?'Berechtigung fehlt.':token?'Sitzung konnte nicht bestätigt werden. Bitte abmelden.':
       e.name==='NotAllowedError'?'Passkey-Vorgang abgebrochen oder abgelaufen.':'Vorgang fehlgeschlagen. Bitte Zugang und Verbindung prüfen.';
   } finally {buttons.forEach(b=>b.disabled=false);}
 }
 el('setup').onsubmit=e=>{
   e.preventDefault();
   run(async()=>{
     const code=el('code').value.trim(), bezeichnung=el('label').value.trim();
     el('code').value='';
     const path='passkey/registrierung/';
     const {challenge_id,publicKey}=await api(path+'start',{einrichtungscode:code});
     const {response}=await navigator.credentials.create({publicKey:PublicKeyCredential.parseCreationOptionsFromJSON(publicKey)});
     await api(path+'abschluss',{challenge_id,bezeichnung,client_data_json:enc(response.clientDataJSON),attestation_object:enc(response.attestationObject)});
     document.querySelector('details').open=false;
     el('status').textContent='Passkey registriert. Bitte anmelden.';
   });
 };
 el('login').onsubmit=e=>{
   e.preventDefault();
   run(async()=>{
     const {challenge_id,publicKey}=await api('anmeldung/start',{konto:el('account').value.trim()});
     const {response,rawId}=await navigator.credentials.get({publicKey:PublicKeyCredential.parseRequestOptionsFromJSON(publicKey)});
     const data=await api('anmeldung/abschluss',{challenge_id,credential_id:enc(rawId),
       client_data_json:enc(response.clientDataJSON),authenticator_data:enc(response.authenticatorData),signatur:enc(response.signature)});
     if(!data.token) throw new Error('Sitzung');
     token=data.token;
     el('access').hidden=true;el('session').hidden=false;
     const me=await api('ich');
     level=me.hoechste_stufe;active=data.konto;el('users').hidden=true;el('products').hidden=false;
     el('status').textContent=me.name+' · Stufe '+me.hoechste_stufe;
   });
 };
 let level,active,expiry;
 function forget(){
   clearTimeout(expiry);
   el('secret').value='';
   el('result').hidden=true;
 }
 function showSecret(label,value){
   forget();
   el('message').textContent=label+' Nur direkt und vertraulich weitergeben. Anzeige für 5 Minuten.';
   el('secret').value=value;
   el('result').hidden=false;
   expiry=setTimeout(forget,300000);
 }
 el('forget').onclick=forget;
 window.addEventListener('pagehide',forget);
 async function sign({publicKey,challenge_id}){
   const {response,rawId}=await navigator.credentials.get({publicKey:PublicKeyCredential.parseRequestOptionsFromJSON(publicKey)});
   return {challenge_id,credential_id:enc(rawId),client_data_json:enc(response.clientDataJSON),
     authenticator_data:enc(response.authenticatorData),signatur:enc(response.signature)};
 }
 async function release(){
   const data=await api('bestaetigung/start',{art:'freigabesitzung'});
   await api('bestaetigung/abschluss',await sign(data));
 }
 function line(parent,tag,value){
   const item=document.createElement(tag);
   item.textContent=value;
   parent.append(item);
   return item;
 }
 const date=s=>new Date(s).toLocaleString('de-AT');
 function describe(v){
   const i=v.inhalt;
   return [v.aktion==='admin.konto_anlegen'?'Administrator anlegen':v.aktion==='admin.passkey_hinzufuegen'?'Passkey hinzufügen':v.aktion,
     'Konto '+i.konto,i.name,i.hoechste_stufe&&'Stufe '+i.hoechste_stufe,i.hardware?'Nur gerätegebunden':'', 'Beantragt von '+v.von,'Grund: '+v.grund].filter(Boolean).join(' · ');
 }
 async function users(){
   const {konten}=await api('konten');
   const {vorgaenge}=await api('vorgaenge');
   const accounts=el('accounts'),target=el('target'),requests=el('requests');
   accounts.replaceChildren();target.replaceChildren();requests.replaceChildren();
   let ready=false;
   for(const k of konten){
     const card=line(accounts,'article','');
     line(card,'b',k.name+' ('+k.id+') · Stufe '+k.hoechste_stufe+(k.gesperrt?' · gesperrt':''));
     if(!k.gesperrt)target.add(new Option(k.id,k.id,false,k.id===active));
     const keys=k.passkeys.filter(p=>!p.widerrufen_am);
     if(!keys.length)line(card,'p','Noch kein aktiver Passkey');
     for(const p of keys){
       if(!k.gesperrt&&k.hoechste_stufe===4&&p.hardware)ready=true;
       line(card,'p',p.bezeichnung+' · '+(p.hardware?'gerätegebunden':'synchronisierbar')+' · '+(p.zuletzt_benutzt?'zuletzt '+date(p.zuletzt_benutzt):'noch nie verwendet'));
     }
   }
   el('missing').hidden=ready||level!==4;
   el('manage').hidden=level!==4;
   el('manage').disabled=!ready;
   if(!vorgaenge.length)line(requests,'p','Keine offenen Vorgänge');
   for(const v of vorgaenge){
     const card=line(requests,'article','');
     line(card,'b',describe(v.inhalt));
     const open=v.status==='offen';
     line(card,'p',open?'Bestätigen bis '+date(v.bestaetigen_bis):'Ausführbar ab '+date(v.ausfuehrbar_ab));
     const base='vorgaenge/'+v.id+'/';
     if(!open&&level===4&&Date.parse(v.ausfuehrbar_ab)<=Date.now()){
       line(card,'button','Jetzt ausführen').onclick=()=>run(async()=>{
         forget();await release();
         const r=await api(base+'ausfuehren',{});
         if(r.einrichtungscode)showSecret('Code für '+r.konto+' bis '+date(r.gueltig_bis)+'.',r.einrichtungscode);
         await users();
       });
     }
     if(level>=2)line(card,'button','Vorgang abbrechen').onclick=()=>{
       const grund=prompt('Grund für den Abbruch von '+describe(v.inhalt));
       if(grund?.trim())run(async()=>{await api(base+'abbrechen',{grund});forget();await users();});
     };
   }
   el('status').textContent=konten.length+' Konten · '+vorgaenge.length+' Vorgänge';
 }
 el('catalog').onclick=()=>{forget();el('users').hidden=true;el('products').hidden=false;el('status').textContent='Artikel';};
 el('people').onclick=()=>run(async()=>{el('products').hidden=true;el('users').hidden=false;await users();});
 el('action').onchange=()=>{
   const fresh=el('action').value==='new';
   el('newFields').disabled=el('newFields').hidden=!fresh;
   el('existing').hidden=el('bound').hidden=fresh;
 };
 el('request').onsubmit=e=>{
   e.preventDefault();
   if(el('manage').disabled||level!==4)return;
   const fresh=el('action').value==='new';
   const inhalt=fresh?{konto:el('identifier').value.trim(),name:el('display').value.trim(),hoechste_stufe:Number(el('level').value)}:
     {konto:el('target').value,hardware:el('hardware').checked};
   const body={aktion:fresh?'admin.konto_anlegen':'admin.passkey_hinzufuegen',inhalt,grund:el('why').value.trim()};
   if(!body.grund||!confirm(describe({...body,von:active})+' – beantragen?'))return;
   run(async()=>{
     forget();await release();
     const r=await api('vorgaenge',body);
     showSecret('Link am zweiten Gerät bis '+date(r.bestaetigen_bis)+' öffnen.',location.origin+'/#'+r.anzeige);
     el('request').reset();el('action').onchange();await users();
   });
 };
 const match=location.hash.match(/^#\/v1\/vorgang\/([a-f0-9-]{36})\/anzeige\?k=([\w-]+)$/);
 if(match){
   history.replaceState(null,'','/');
   el('access').hidden=true;el('review').hidden=false;
   const base='vorgang/'+match[1]+'/',k=match[2];
   run(async()=>{
     const r=await api(base+'anzeige?k='+k);
     el('facts').textContent=describe(r.vorgang)+'\n\n'+JSON.stringify(r.vorgang,null,2);
     el('status').textContent=r.hinweis;
     el('approve').hidden=false;
     el('approve').onclick=()=>run(async()=>{
       const result=await api(base+'bestaetigen',{k,...await sign(r)});
       el('approve').hidden=true;
       el('status').textContent='Bestätigt. Ausführbar ab '+date(result.ausfuehrbar_ab);
     });
   });
 }
 let pending;
 function clearPreview(){
   pending=undefined;
   el('preview').textContent='';
   el('save').hidden=true;
 }
 async function list(){
   const data=await api('artikel');
   const items=el('items');
   items.replaceChildren();
   for(const a of data.artikel){
     const row=document.createElement('p');
     const price=a.brutto_cent===null?'Preis offen':(Number(a.brutto_cent)/100).toLocaleString('de-AT',{style:'currency',currency:'EUR'});
     row.textContent=a.nummer+' · '+a.name+' · '+a.status+' · '+price+' · Bestand '+(a.bestand??'unbekannt')+' · Bilder '+a.bilder;
     items.append(row);
   }
   el('status').textContent=data.weitere?'Neueste 100 Artikel':data.artikel.length+' Artikel';
 }
 el('list').onclick=()=>run(list);
 el('draft').oninput=clearPreview;
 el('draft').onsubmit=e=>{
   e.preventDefault();
   run(async()=>{
     clearPreview();
     const file=el('file').files[0];
     if(file.size>32768)throw new Error('CSV');
     const fields={nummer:el('number').value,hersteller:el('maker').value,gruppe:el('group').value,grund:el('reason').value};
     for(const field of el('draft').elements)field.disabled=true;
     try{
       fields.csv=new TextDecoder('utf-8',{fatal:true}).decode(await file.arrayBuffer());
       const data=await api('artikel/entwurf',{...fields,speichern:false});
       el('preview').textContent=data.quelle+' → '+data.nummer+' · '+data.name+' · '+data.hersteller+' · '+data.gruppe;
       pending=fields;
       el('save').hidden=false;
       el('status').textContent='Vorschau ohne Buchung';
     }finally{for(const field of el('draft').elements)field.disabled=false;}
   });
 };
 el('save').onclick=()=>run(async()=>{
   if(!pending)return;
   const body={...pending,speichern:true};
   clearPreview();
   await api('artikel/entwurf',body);
   el('draft').reset();
   await list();
 });
 el('logout').onclick=()=>run(async()=>{
   forget();el('request').reset();el('action').onchange();for(const id of ['accounts','requests','target'])el(id).replaceChildren();
   try{await api('abmeldung',{});}finally{
   clearPreview();el('draft').reset();el('items').replaceChildren();token=undefined;el('session').hidden=true;el('access').hidden=false;}
   el('status').textContent='Abgemeldet.';
 });
})();
