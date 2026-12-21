// Co-author: OpenAI Codex
'use strict';
(() => {
 const el = id => document.getElementById(id);

 const enc = bytes => btoa(Array.from(new Uint8Array(bytes), x => String.fromCharCode(x)).join(''))
   .replaceAll('+','-').replaceAll('/','_').replace(/=+$/,'');
 async function api(path, body,approval) {
   const headers = {'Content-Type':'application/json'};
   headers['X-PPC-Admin']='1';
   if(approval)headers['PPC-Bestaetigung']=approval;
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
       403:t('Keine Berechtigung.','Access denied.'),409:!panel.hidden?t('Version geändert. Seite neu laden.','Revision changed. Reload the page.'):!el('jobs').hidden?t('Auftragsstatus geändert. Bitte aktualisieren.','Job status changed. Refresh the list.'):t('Konflikt. Artikeldaten prüfen.','Conflict. Check product data.'),
       422:t('PDF konnte nicht erstellt werden.','Unable to render PDF.'),429:t('Anmeldung vorübergehend gesperrt.','Sign-in temporarily locked.')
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
     canPublish=me.hoechste_stufe>=3;
     el('templates').hidden=el('delivery').hidden=!canRetry||!me.lab;
     panel.hidden=true;
     if(me.lab&&canRetry&&['templates','delivery'].includes(view))await studio(view);
     if(view==='people'){await people();}
     if(view==='queue'){monitorUntil=Date.now()+120000;el('products').hidden=true;el('jobs').hidden=false;await jobs();}
 }
 const en=new URLSearchParams(location.search).get('lang')==='en';
 const t=(de,english)=>en?english:de;
 const templates={confirmation:t('Bestellbestätigung','Order confirmation'),invoice:t('Rechnung','Invoice'),correction:t('Korrektur','Correction'),withdrawal:t('Rücktritt','Withdrawal')};
 for(const [key,name] of Object.entries(templates))el('mailKind').add(new Option(name,key));
 const labels={
 'Vorlagen':'Templates','Versand':'Delivery',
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
 let canPublish=false,historyData,lastKind='invoice';
 const panel=el('studio');
 function field(parent,id,title,options){
   const label=add(parent,'label',title);
   const item=add(label,options?'select':'input','');
   item.id=id;
   if(options)for(const [value,name] of Object.entries(options))item.add(new Option(name,value));
   else item.maxLength=180;
   return item;
 }
 function action(parent,id,title,fn){
   const button=add(parent,'button',title);
   button.id=id;button.onclick=()=>run(fn);return button;
 }
 function versions(scope){return historyData.versions.filter(v=>v.scope===scope);}
 function latest(scope){return versions(scope)[0]||{revision:1,settings:null};}
 function defaults(scope){
   return {intro:'',note:'',color:scope==='withdrawal'?'#126659':'#1f4e79',
     size:scope==='withdrawal'?12:scope==='confirmation'?11:10};
 }
 async function studio(view,scope=lastKind){
   rememberView(view);
   panel.replaceChildren();
   panel.hidden=false;
   for(const name of ['jobs','users','products'])el(name).hidden=true;
   historyData=await api('templates');
   if(view==='delivery')delivery();
   else editor(scope);
 }
 async function approve(body){
   const {challenge_id,publicKey}=await api('templates/authorize',{art:'aktion',pfad:'/v1/templates/release',koerper:body});
   const {response,rawId}=await navigator.credentials.get({publicKey:PublicKeyCredential.parseRequestOptionsFromJSON(publicKey)});
   const {bestaetigung_id}=await api('templates/confirm',{challenge_id,credential_id:enc(rawId),
     client_data_json:enc(response.clientDataJSON),authenticator_data:enc(response.authenticatorData),signatur:enc(response.signature)});
   return api('templates/release',body,bestaetigung_id);
 }
 function editor(scope){
   lastKind=scope;
   const current=latest(scope);
   el('status').textContent=t('Aktiv in ShopLab','Active in ShopLab')+' · '+templates[scope]+' · v'+current.revision;
   add(panel,'h2',t('PDF-Vorlagen','PDF templates'));
   const select=field(panel,'documentKind',t('Belegart','Document type'),templates);
   select.value=scope;
   const grid=add(panel,'div','');grid.className='editorGrid';
   const form=add(grid,'div','');
   const intro=field(form,'intro',t('Einleitung','Introduction'));
   const note=field(form,'note',t('Zusatztext','Additional text'));
   const color=field(form,'accent',t('Akzentfarbe','Accent colour'),{'#1f4e79':t('Blau','Blue'),'#126659':t('Grün','Green'),'#50376e':t('Violett','Purple'),'#263746':t('Graphit','Graphite')});
   const size=field(form,'fontSize',t('Grundschrift','Body text'),{'10':'10 pt','11':'11 pt','12':'12 pt'});
   const side=add(grid,'div','');
   add(side,'b',t('Live-Vorschau · Auszug','Live preview · excerpt'));
   const sheet=add(side,'div','');sheet.className='sheet';
   const head=add(sheet,'h3',scope==='correction'?t('Gutschrift','Credit note'):templates[scope]);
   const lead=add(sheet,'p','');
   add(sheet,'hr','');
   add(sheet,'small',t('Positionen und Pflichtangaben bleiben geschützt.','Items and required fields are protected.'));
   const tail=add(sheet,'p','');
   const settings=()=>({intro:intro.value.trim(),note:note.value.trim(),color:color.value,size:Number(size.value)});
   function paintSample(){
     const values=settings();
     head.style.color=values.color;sheet.style.borderTopColor=values.color;
     sheet.style.fontSize=values.size+'pt';
     lead.textContent=values.intro||{
       invoice:'Vielen Dank für Ihren Auftrag. Wir berechnen Ihnen folgende Leistungen.',
       confirmation:'Vielen Dank für Ihre Bestellung. Wir bestätigen Ihnen folgende Artikel und Preise.',
       correction:'Wir erstatten Ihnen zur Rechnung RE-2027-000001 vom 15.01.2027 den folgenden Betrag.',
       withdrawal:'Wir haben Ihre Rücktrittserklärung zur Musterbestellung AU-2027-000001 erhalten. Diese Eingangsbestätigung enthält keine Aussage zur Prüfung oder Rückzahlung.'
     }[scope];
     tail.textContent=values.note;
   }
   function loadSettings(data){
     const x=data||defaults(scope);
     intro.value=x.intro;note.value=x.note;color.value=x.color;size.value=x.size;
     paintSample();
   }
   form.oninput=paintSample;loadSettings(current.settings);
   select.onchange=()=>{if(JSON.stringify(settings())!==JSON.stringify(current.settings||defaults(scope))&&!confirm(t('Entwurf verwerfen?','Discard draft?'))){select.value=scope;return;}
     panel.replaceChildren();editor(select.value);};
   action(side,'renderDraft',t('Vollständiges Muster-PDF öffnen','Open full sample PDF'),async()=>{
     const tab=window.open('about:blank','_blank');if(!tab)throw Error('popup');
     tab.opener=null;
     try{
       const data=await api('templates/preview',{scope,settings:settings(),base:current.revision,reason:''});
       const bytes=Uint8Array.from(atob(data.pdf.replaceAll('-','+').replaceAll('_','/')),c=>c.charCodeAt(0));
       const url=URL.createObjectURL(new Blob([bytes],{type:'application/pdf'}));
       const release=()=>{URL.revokeObjectURL(url);samples.delete(release);};
       samples.add(release);setTimeout(release,60000);
       tab.location.replace(url);
       el('status').textContent=t('Entwurf geöffnet · keine Freigabe','Draft opened · not published');
     }catch(e){tab.close();throw e;}
   });
   add(panel,'p',t('Leere Felder verwenden den Standardtext. Änderungen gelten nur für neue ShopLab-PDFs.','Empty fields use default text. Changes apply only to new ShopLab PDFs.'));
   const reason=field(panel,'editionReason',t('Änderungsgrund','Reason for change'));
   reason.required=true;
   async function publish(restore){
     if(!reason.value.trim()){reason.value='';reason.reportValidity();return;}
     const body={scope,base:current.revision,reason:reason.value.trim(),restore,settings:restore?null:settings()};
     if(!confirm(templates[scope]+' · '+(restore?t('Wiederherstellen von v','Restore from v')+restore:t('Entwurf freigeben','Publish draft'))+' → v'+(current.revision+1)+'?'))return;
     await approve(body);
     await studio('templates',scope);
   }
   if(canPublish)action(panel,'publish',t('Mit Passkey freigeben','Publish with passkey'),()=>publish(null));
   else add(panel,'p',t('Freigabe ab Stufe 3.','Publishing requires level 3.'));
   add(panel,'h3',t('Versionsverlauf','Version history'));
   for(const v of [...versions(scope),{revision:1,actor:t('Grundvorlage','Base template'),settings:null}]){
     const row=add(panel,'article','');
     add(row,'b','v'+v.revision+' · '+v.actor+(v.at?' · '+date(v.at):'')+(v.revision===current.revision?t(' · aktiv',' · active'):''));
     if(v.reason)add(row,'p',v.reason+(v.restore?' · ↶ v'+v.restore:''));
     if(v.revision!==current.revision){
       action(row,'load'+v.revision,t('In den Editor laden','Load into editor'),async()=>{loadSettings(v.settings);el('status').textContent=t('Geladen · v','Loaded · v')+v.revision;intro.focus();});
       if(canPublish)action(row,'restore'+v.revision,t('Als neue Version wiederherstellen','Restore as new version'),()=>publish(v.revision));
     }
   }
 }
 function delivery(){
   const customer=historyData.customer,current=latest(customer);
   const route=current.settings||'email';
   const label={email:t('E-Mail · Mailpit','Email · Mailpit'),paper:t('Papier','Paper')};
   el('status').textContent=customer+' · '+label[route];
   add(panel,'h2',t('Versand · Musterkunde ','Delivery · sample customer ')+customer);
   add(panel,'p',t('Die Auswahl gilt für neue Aufträge auf dieser Seite. Keine externe Zustellung.','Applies to new requests on this page. No external delivery.'));
   const choice=field(panel,'route',t('Versandweg','Delivery method'),label);
   choice.value=route;
   const why=field(panel,'routeReason',t('Änderungsgrund','Reason'));why.required=true;
   action(panel,'setRoute',t('Versandweg speichern','Save preference'),async()=>{
     if(!why.value.trim()){why.reportValidity();return;}
     await api('templates/release',{scope:customer,base:current.revision,settings:choice.value,reason:why.value.trim()});
     await studio('delivery');
   });
   const kind=field(panel,'dispatchKind',t('Musterbeleg','Sample document'),templates);
   kind.value=lastKind;
   kind.onchange=()=>{lastKind=kind.value;};
   action(panel,'dispatch',t('Testauftrag erstellen · ','Create test job · ')+label[route],async()=>{
     if(choice.value!==route){el('status').textContent=t('Versandweg zuerst speichern.','Save the preference first.');return;}
     if(!confirm(templates[kind.value]+' · '+label[route]+'?'))return;
     const job=await api('jobs/mail-probe',{customer:true,capture:true,kind:kind.value,route_revision:current.revision});
     if(job.paper)await studio('delivery');
     else{rememberView('queue');el('jobs').hidden=false;el('jobState').value='all';await jobs();}
   });
   const log=add(panel,'details','');add(log,'summary',t('Änderungsverlauf','Change history'));
   for(const v of versions(customer))add(log,'p',date(v.at)+' · '+v.actor+' · '+label[v.settings]+' · '+v.reason);
   add(panel,'h3',t('Druckaufträge','Print jobs'));
   if(!historyData.paper.length)add(panel,'p',t('Keine Druckaufträge.','No print jobs.'));
   for(const job of historyData.paper){
     const card=add(panel,'article','');
     add(card,'b',templates[job.kind]+' · v'+job.revision+' · '+date(job.at));
     add(card,'p',job.printed?t('Druck bestätigt ','Print confirmed ')+date(job.printed):job.available?t('Druck offen','Awaiting print'):t('Muster abgelaufen','Sample expired'));
     if(job.available){
       sampleButtons(card,{id:job.id,purpose:job.kind,receipt:{attachment_sha256:job.sha256}});
       if(!job.printed)action(card,'print-'+job.id,t('Druck bestätigen','Confirm print'),async()=>{
         if(!confirm(t('Hast du das Muster gedruckt?','Did you print the sample?')))return;
         await api('templates/printed',{id:job.id});await studio('delivery');
       });
     }
   }
 }
 for(const view of ['templates','delivery'])el(view).onclick=()=>run(()=>studio(view));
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
 let monitorUntil=0,monitorTimer;
 function monitor(){
   clearTimeout(monitorTimer);
   if(Date.now()>monitorUntil||el('session').hidden||el('jobs').hidden)return;
   monitorTimer=setTimeout(()=>{
     if(el('session').hidden||el('jobs').hidden)return;
     if(document.hidden||el('jobState').disabled||el('jobsList').querySelector('details[open],input:focus')||Array.from(el('jobsList').querySelectorAll('input')).some(i=>i.value)){monitor();return;}
     run(jobs);
   },8000);
 }
 async function jobs(){
   clearTimeout(monitorTimer);
   const list=el('jobsList');
   list.replaceChildren();
   el('mailPanel').hidden=el('jobProbe').hidden=true;
   const data=await api('jobs?state='+el('jobState').value);
   el('mailPanel').hidden=el('jobProbe').hidden=!canRetry||!data.probes;
   el('status').textContent=data.jobs.length===1?t('1 Auftrag','1 job'):data.jobs.length+(data.more?'+':'')+t(' Aufträge',' jobs');
   if(Date.now()<monitorUntil&&data.jobs.some(j=>['running','queued'].includes(j.state))){
     el('status').textContent+=t(' · Statusabfrage alle 8 s für bis zu 2 Minuten',' · Checking every 8 s for up to 2 minutes');
     monitor();
   }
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
     if(captured)add(card,'p',t('Vorlage v','Template v')+j.revision);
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
   if(view==='queue')monitorUntil=Date.now()+120000;
   panel.hidden=true;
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
     monitorUntil=Date.now()+120000;el('jobState').value='all';
     await jobs();
   });
 };
 el('mailProbe').onclick=()=>{
   if(!confirm(t('Test nur an M-Con discard übergeben?','Submit test to M-Con discard only?')))return;
   run(async()=>{
     await api('jobs/mail-probe',{kind:el('mailKind').value});
     monitorUntil=Date.now()+120000;el('jobState').value='all';
     await jobs();
   });
 };
 el('jobProbe').onclick=()=>{
   if(!confirm(t('Lokalen Test mit beabsichtigtem Fehler anlegen?','Create a local test with an intentional failure?')))return;
   run(async()=>{
     await api('jobs/probe',{});
     monitorUntil=Date.now()+120000;el('jobState').value='all';
     await jobs();
   });
 };
 el('refreshJobs').onclick=()=>{monitorUntil=Date.now()+120000;run(jobs);};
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
   panel.replaceChildren();panel.hidden=true;releaseSamples();clearUsers();el('jobsList').replaceChildren();el('jobState').value='all';canRetry=false;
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
