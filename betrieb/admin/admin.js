// Co-author: OpenAI Codex
'use strict';
(() => {
 const el = id => document.getElementById(id);

 const enc = bytes => btoa(Array.from(new Uint8Array(bytes), x => String.fromCharCode(x)).join(''))
   .replaceAll('+','-').replaceAll('/','_').replace(/=+$/,'');
 async function api(path, body) {
   const headers = {'Content-Type':'application/json'};
   headers['X-PPC-Admin']='1';
   const response = await fetch('/api/v1/'+path,{method:body?'POST':'GET',headers,
     body:JSON.stringify(body),cache:'no-store',credentials:'same-origin',mode:'same-origin',
     redirect:'error',signal:AbortSignal.timeout(15000)});
   if (!response.ok) {
     const err=new Error('API');err.status=response.status;throw err;
   }
   return response.status===204?{}:response.json();
 }
 async function run(fn) {
   const buttons = document.querySelectorAll('button');
   if(el('jobState').disabled)return;el('jobState').disabled=true;
   buttons.forEach(b=>b.disabled=true);
   el('status').textContent=t('Bitte warten …','Please wait …');
   try {await fn();}
   catch (e) {
     if(e.status===401&&!el('session').hidden){releaseSamples();clearUsers();el('jobsList').replaceChildren();clearPreview();el('draft').reset();el('items').replaceChildren();el('session').hidden=true;el('access').hidden=false;canRetry=false;}
     el('status').textContent=({
       400:t('Eingaben prüfen.','Check your input.'),401:t('Zugang oder Sitzung ungültig.','Invalid login or session.'),
       403:t('Keine Berechtigung.','Access denied.'),409:!el('jobs').hidden?t('Auftragsstatus geändert. Bitte aktualisieren.','Job status changed. Refresh the list.'):t('Konflikt. Artikeldaten prüfen.','Conflict. Check product data.'),
       429:t('Anmeldung vorübergehend gesperrt.','Sign-in temporarily locked.')
     })[e.status]||t('Vorgang abgebrochen oder Verbindung fehlgeschlagen.','Cancelled or connection failed.');
   } finally {el('jobState').disabled=false;buttons.forEach(b=>b.disabled=false);}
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
     await api('anmeldung/abschluss',{challenge_id,credential_id:enc(rawId),
       client_data_json:enc(response.clientDataJSON),authenticator_data:enc(response.authenticatorData),signatur:enc(response.signature)});
     await resume();
   });
 };
 async function resume(){
     const me=await api('ich');el('access').hidden=true;el('session').hidden=false;canRetry=me.hoechste_stufe>=2;el('jobs').hidden=true;
     el('users').hidden=true;el('products').hidden=false;
     el('status').textContent=me.name+t(' · Stufe ',' · Level ')+me.hoechste_stufe;
     const view=new URLSearchParams(location.search).get('view');
     if(view==='people'){await people();}
     if(view==='queue'){el('products').hidden=true;el('jobs').hidden=false;await jobs();}
 }
 const en=new URLSearchParams(location.search).get('lang')==='en';
 const t=(de,english)=>en?english:de;
 const templates={confirmation:t('Bestellbestätigung','Order confirmation'),invoice:t('Rechnung','Invoice'),correction:t('Korrektur','Correction'),withdrawal:t('Rücktritt','Withdrawal')};
 for(const [key,name] of Object.entries(templates))el('mailKind').add(new Option(name,key));
 const labels={
 'PDF mit Mailpit prüfen':'Check PDF with Mailpit',
 'M-Con · Testvorlage':'M-Con · Test template','Mailtest ohne Zustellung':'Test mail without delivery',
 'Testauftrag mit Fehler starten':'Create a failing test job','Warteschlange':'Queue','Hintergrundaufträge':'Background jobs','Aktualisieren':'Refresh',
 'Offene Punkte zuerst. Unklare Zustellungen müssen vor einer Wiederholung abgeglichen werden.':'Open items first. Reconcile uncertain deliveries before retrying.',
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
 let canRetry=false;
 const states={
   all:t('Alle','All'),queued:t('Wartend','Queued'),running:t('In Arbeit','Running'),
   uncertain:t('Abgleich nötig','Needs reconciliation'),failed:t('Fehlgeschlagen','Failed'),
   expired:t('Abgelaufen','Expired'),done:t('Erledigt','Completed')
 };
 const errors={
   temporary:t('Vorübergehender Fehler','Temporary failure'),
   permanent:t('Ablehnung','Rejected'),unknown:t('Bestätigung fehlt','Missing acknowledgement'),
   expired:t('Frist überschritten','Deadline passed'),lease_lost:t('Bearbeitungszeit abgelaufen','Lease expired')
 };
 for(const [key,value] of Object.entries(states))el('jobState').add(new Option(value,key));
 const date=value=>new Date(value).toLocaleString(en?'en-GB':'de-AT');
 function add(parent,tag,text){
   const item=document.createElement(tag);item.textContent=text;parent.append(item);return item;
 }
 function sampleButtons(card,j){
   for(const preview of [true,false]){
     const label=preview?t('PDF-Vorschau','Preview PDF'):t('PDF herunterladen','Download PDF');
     const button=add(card,'button',label);
     button.onclick=()=>run(async()=>{
       const tab=preview?window.open('about:blank','_blank'):null;
       if(preview&&!tab){
         el('status').textContent=t('Neuen Tab erlauben oder PDF herunterladen.','Allow a new tab or download the PDF.');
         return;
       }
       if(tab)tab.opener=null;
       try{
         const sample=await api('jobs/sample-pdf',{id:j.id});
         const bytes=Uint8Array.from(atob(sample.pdf.replaceAll('-','+').replaceAll('_','/')),c=>c.charCodeAt(0));
         const hash=Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',bytes)),b=>b.toString(16).padStart(2,'0')).join('');
         if(hash!==sample.sha256||hash!==j.receipt.attachment_sha256){
           if(tab)tab.close();
           el('status').textContent=t('PDF-Prüfsumme stimmt nicht.','PDF checksum mismatch.');
           return;
         }
         const url=URL.createObjectURL(new Blob([bytes],{type:'application/pdf'}));
         const timer=setTimeout(()=>release(),60000);
         function release(){
           clearTimeout(timer);
           URL.revokeObjectURL(url);
           samples.delete(release);
         }
         samples.add(release);
         if(tab)tab.location.replace(url);
         else {
           const link=document.createElement('a');
           link.href=url;
           link.download='ShopLab-'+j.purpose.split('.').pop()+'-'+j.id+'.pdf';
           link.click();
         }
         el('status').textContent=t('PDF-Prüfsumme bestätigt.','PDF checksum verified.');
       }catch(error){
         if(tab)tab.close();
         if([404,409].includes(error.status)){
           el('status').textContent=t('Muster abgelaufen oder nicht prüfbar.','Sample expired or unverifiable.');
           return;
         }
         throw error;
       }
     });
   }
 }
 const samples=new Set();
 function releaseSamples(){for(const release of samples)release();}
 window.addEventListener('pagehide',releaseSamples);
 async function jobs(){
   const list=el('jobsList');
   list.replaceChildren();
   el('mailPanel').hidden=el('jobProbe').hidden=true;
   const data=await api('jobs?state='+el('jobState').value);
   el('mailPanel').hidden=el('jobProbe').hidden=!canRetry||!data.probes;
   el('status').textContent=data.jobs.length===1?t('1 Auftrag','1 job'):data.jobs.length+(data.more?'+':'')+t(' Aufträge',' jobs');
   if(!data.jobs.length)add(list,'p',t('Keine passenden Aufträge.','No matching jobs.'));
   for(const j of data.jobs){
     const card=add(list,'article','');
     const captured=j.purpose.startsWith('lab.mail.capture.');
     const purpose=captured?'Mailpit · '+templates[j.purpose.split('.').pop()]+' · PDF':j.purpose.startsWith('lab.mail.')?'M-Con · '+templates[j.purpose.slice(9)]+' · discard':j.purpose==='lab.retry_probe'?t('Wiederfreigabe · lokaler Test','Retry · local test'):j.purpose==='catalog.draft_probe'?t('Artikelentwurf · lokaler Test','Product draft · local test'):j.purpose;
     add(card,'b',purpose+' · '+states[j.state]);
     add(card,'p',t('Versuche ','Attempts ')+j.attempts+'/5 · '+t('Freigaben ','Releases ')+j.generation);
     if(j.error)add(card,'p',errors[j.error]||j.error);
     if(j.state==='queued')add(card,'p',t('Fällig ','Due ')+date(j.next));
     if(j.lease)add(card,'p',t('In Arbeit bis ','Lease until ')+date(j.lease));
     if(j.completed)add(card,'p',t('Erledigt ','Completed ')+date(j.completed));
     const details=add(card,'details','');
     add(details,'summary',t('Auftragsdetails','Job details'));
     add(details,'p','ID '+j.id+' · Revision '+j.revision);
     add(details,'p',t('Journalereignis ','Journal event ')+j.event);
     add(details,'p',t('Erstellt ','Created ')+date(j.created)+' · '+t('Frist ','Deadline ')+date(j.expires));
     if(j.receipt){
       const r=j.receipt;
       if(captured)add(card,'p',t('Eine Testmail empfangen · Rohmail und PDF geprüft','One test message received · raw mail and PDF verified'));
       else add(card,'p',t('Test ohne Zustellung','Test without delivery')+' · '+r.state);
       if(captured&&canRetry){
         if(j.preview)sampleButtons(card,j);
         else add(card,'p',t('Kein gespeichertes Muster verfügbar.','No stored sample available.'));
       }
       add(details,'p','M-Con ID '+r.message_id);
       for(const [name,value] of [['Mail',r.mail_sha256],[t('Anhang','Attachment'),r.attachment_sha256],['JSON',r.request_sha256]])
         add(details,'p',name+' SHA-256 '+value);
     }
     if(j.state==='failed'&&canRetry){
       const form=add(card,'form','');
       const label=add(form,'label',t('Grund der erneuten Freigabe','Reason for release'));
       const reason=add(label,'input','');reason.required=true;reason.maxLength=500;
       add(form,'button',t('Erneut freigeben','Release again'));
       form.onsubmit=e=>{
         e.preventDefault();
         if(!reason.value.trim()||!confirm(t('Auftrag wieder einreihen? ','Requeue job? ')+j.id))return;
         run(async()=>{
           await api('jobs/retry',{id:j.id,generation:j.generation,reason:reason.value.trim()});
           await jobs();
         });
       };
     }
   }
 }
 function rememberView(view){
   const url=new URL(location.href);
   url.searchParams.set('view',view);
   history.replaceState(null,'',url);
 }
 el('queue').onclick=()=>run(async()=>{
   rememberView('queue');
   el('users').hidden=true;el('products').hidden=true;el('jobs').hidden=false;
   await jobs();
 });
 function captureHint(){
   const kind=el('mailKind').value;
   el('captureHint').textContent=
     (kind==='correction'?t('Beispiel für die Korrektur ist eine Gutschrift. ','The correction example is a credit note. '):'')+
     t('Mailpit prüft eine Mustermail mit PDF im isolierten Postfach. Der Texttest unten verwirft die Mail. Beide Tests bleiben intern.','Mailpit checks a sample email with a PDF in an isolated inbox. The text test below discards the message. Both tests stay internal.');
 }
 el('mailKind').onchange=captureHint;
 captureHint();
 el('mailCapture').onclick=()=>{
   if(!confirm(t('PDF im isolierten Testpostfach prüfen?','Check the PDF in the isolated test inbox?')))return;
   run(async()=>{
     await api('jobs/mail-probe',{kind:el('mailKind').value,capture:true});
     el('jobState').value='all';
     await jobs();
   });
 };
 el('mailProbe').onclick=()=>{
   if(!confirm(t('Test nur an M-Con discard übergeben?','Submit test to M-Con discard only?')))return;
   run(async()=>{
     await api('jobs/mail-probe',{kind:el('mailKind').value});
     el('jobState').value='all';
     await jobs();
   });
 };
 el('jobProbe').onclick=()=>{
   if(!confirm(t('Lokalen Test mit beabsichtigtem Fehler anlegen?','Create a local test with an intentional failure?')))return;
   run(async()=>{
     await api('jobs/probe',{});
     el('jobState').value='all';
     await jobs();
   });
 };
 el('refreshJobs').onclick=()=>run(jobs);
 el('jobState').onchange=()=>run(jobs);
 function clearUsers(){el('accounts').replaceChildren();}
 el('catalog').onclick=()=>{rememberView('catalog');el('jobs').hidden=true;el('users').hidden=true;el('products').hidden=false;el('status').textContent=t('Artikel','Products');};
 el('people').onclick=()=>run(people);
 async function people(){rememberView('people');el('jobs').hidden=true;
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
   releaseSamples();clearUsers();el('jobsList').replaceChildren();el('jobState').value='all';canRetry=false;
   try{await api('abmeldung',{});}finally{
   clearPreview();el('draft').reset();el('items').replaceChildren();el('session').hidden=true;el('access').hidden=false;}
   el('status').textContent=t('Abgemeldet.','Signed out.');
 });
 run(async()=>{
   try{await resume();}catch(e){
     if(e.status!==401)throw e;
     el('status').textContent='';
   }
 });
})();
