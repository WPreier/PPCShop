// Co-author: OpenAI Codex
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
   el('status').textContent=t('Bitte warten …','Please wait …');
   try {await fn();}
   catch (e) {
     el('status').textContent=({
       400:t('Eingaben prüfen.','Check your input.'),401:t('Zugang oder Sitzung ungültig.','Invalid login or session.'),
       403:t('Keine Berechtigung.','Access denied.'),409:t('Konflikt. Artikeldaten prüfen.','Conflict. Check product data.'),
       429:t('Anmeldung vorübergehend gesperrt.','Sign-in temporarily locked.')
     })[e.status]||t('Vorgang abgebrochen oder Verbindung fehlgeschlagen.','Cancelled or connection failed.');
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
     el('status').textContent=t('Passkey registriert. Bitte anmelden.','Passkey registered. Please sign in.');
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
     el('users').hidden=true;el('products').hidden=false;
     el('status').textContent=me.name+t(' · Stufe ',' · Level ')+me.hoechste_stufe;
   });
 };
 const en=new URLSearchParams(location.search).get('lang')==='en';
 const t=(de,english)=>en?english:de;
 const labels={
 'PPC · INTERN':'PPC · INTERNAL','Kontokennung':'Account ID','Mit Passkey anmelden':'Sign in with a passkey',
 'Passkey einrichten':'Set up a passkey','Verwende den einmaligen Code der Serverkonsole.':'Use the one-time code from the server console.',
 'Einrichtungscode':'Enrollment code','Schlüsselname':'Key label','Passkey registrieren':'Register passkey',
 'Artikel':'Products','Konten & Passkeys':'Accounts & passkeys','Abmelden':'Sign out','Administratoren':'Administrators',
 'Artikel laden':'Load products','CSV als Artikelentwurf':'Import a product draft from CSV',
 'Eine Datenzeile pro Datei. Hersteller und Gruppe müssen bereits bestehen.':'One row per file. Manufacturer and group must already exist.',
 'Muster herunterladen':'Download sample','CSV-Datei':'CSV file','Interne Artikelnummer':'Internal product number',
 'Hersteller-ID':'Manufacturer ID','Gruppen-ID':'Group ID','Grund':'Reason','Vorschau prüfen':'Check preview','Als Entwurf speichern':'Save draft',
 'Zugänge verwalten Administratoren interaktiv auf dem Server, lokal oder per SSH.':'Administrators manage access interactively on the server, locally or over SSH.'
 };
 if(en){
   document.documentElement.lang='en';
   const tree=document.createTreeWalker(document.querySelector('main'),NodeFilter.SHOW_TEXT);
   while(tree.nextNode()){
     const node=tree.currentNode;
     if(Object.hasOwn(labels,node.data.trim()))node.data=labels[node.data.trim()];
   }
   el('label').placeholder='e.g. Office';
 }
 const theme=el('theme');
 let dark=matchMedia('(prefers-color-scheme: dark)').matches;
 function paint(){
   document.documentElement.classList.toggle('dark',dark);
   theme.textContent=dark?t('Hell','Light'):t('Dunkel','Dark');
 }
 theme.onclick=()=>{dark=!dark;paint();};
 paint();
 function clearUsers(){el('accounts').replaceChildren();}
 el('catalog').onclick=()=>{el('users').hidden=true;el('products').hidden=false;el('status').textContent=t('Artikel','Products');};
 el('people').onclick=()=>run(async()=>{
   el('products').hidden=true;el('users').hidden=false;
   clearUsers();
   const {konten}=await api('konten');
   for(const k of konten){
     const card=document.createElement('article');
     const heading=document.createElement('b');
     heading.textContent=k.name+' ('+k.id+') · '+t('Stufe ','Level ')+k.hoechste_stufe+(k.gesperrt?t(' · gesperrt',' · locked'):'');
     card.append(heading);
     const keys=k.passkeys.filter(p=>!p.widerrufen_am);
     if(!keys.length){const empty=document.createElement('p');empty.textContent=t('Kein aktiver Passkey','No active passkey');card.append(empty);}
     for(const p of keys){
       const line=document.createElement('p');
       line.textContent=p.bezeichnung+' · '+(p.hardware?t('gerätegebunden','device-bound'):t('synchronisierbar','syncable'))+' · '+
        (p.zuletzt_benutzt?t('zuletzt ','last used ')+new Date(p.zuletzt_benutzt).toLocaleString(en?'en-GB':'de-AT'):t('noch nie verwendet','never used'));
       card.append(line);
     }
     el('accounts').append(card);
   }
   el('status').textContent=konten.length+t(' Konten',' accounts');
 });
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
     const price=a.brutto_cent===null?t('Preis offen','Price pending'):(Number(a.brutto_cent)/100).toLocaleString(en?'en-GB':'de-AT',{style:'currency',currency:'EUR'});
     row.textContent=a.nummer+' · '+a.name+' · '+(en?({entwurf:'draft',aktiv:'active',gesperrt:'locked'}[a.status]||a.status):a.status)+' · '+price+t(' · Bestand ',' · Stock ')+(a.bestand??t('unbekannt','unknown'))+t(' · Bilder ',' · Images ')+a.bilder;
     items.append(row);
   }
   el('status').textContent=data.weitere?t('Neueste 100 Artikel','Latest 100 products'):data.artikel.length+t(' Artikel',' products');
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
       el('status').textContent=t('Vorschau ohne Buchung','Preview only');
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
   clearUsers();
   try{await api('abmeldung',{});}finally{
   clearPreview();el('draft').reset();el('items').replaceChildren();token=undefined;el('session').hidden=true;el('access').hidden=false;}
   el('status').textContent=t('Abgemeldet.','Signed out.');
 });
})();
