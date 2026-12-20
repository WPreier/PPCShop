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
   const response = await fetch('/v1/'+path,{method:body?'POST':'GET',headers,
     body:JSON.stringify(body),cache:'no-store',credentials:'omit',mode:'same-origin',
     redirect:'error',signal:AbortSignal.timeout(15000)});
   if (!response.ok) throw new Error('API');
   return response.status===204?{}:response.json();
 }
 async function run(fn) {
   const buttons = document.querySelectorAll('button');
   buttons.forEach(b=>b.disabled=true);
   el('status').textContent='Bitte warten …';
   try {await fn();}
   catch (e) {
     el('status').textContent=token?'Sitzung konnte nicht bestätigt werden. Bitte abmelden.':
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
 el('logout').onclick=()=>run(async()=>{
   await api('abmeldung',{});
   token=undefined;el('session').hidden=true;el('access').hidden=false;
   el('status').textContent='Abgemeldet.';
 });
})();
