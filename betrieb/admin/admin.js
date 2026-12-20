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
     el('status').textContent=e.status===409?'Konflikt. Artikelnummer, GTIN und Herstellernummer prüfen.':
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
     el('status').textContent=me.name+' · Stufe '+me.hoechste_stufe;
   });
 };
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
   await api('abmeldung',{});
   clearPreview();el('draft').reset();el('items').replaceChildren();token=undefined;el('session').hidden=true;el('access').hidden=false;
   el('status').textContent='Abgemeldet.';
 });
})();
