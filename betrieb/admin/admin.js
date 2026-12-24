// Co-author: OpenAI Codex
'use strict';
(() => {
 const el = id => document.getElementById(id);

 const enc = bytes => btoa(Array.from(new Uint8Array(bytes), x => String.fromCharCode(x)).join(''))
   .replaceAll('+','-').replaceAll('/','_').replace(/=+$/,'');
 async function api(path, body,approval) {
   const headers = {'Content-Type':'application/json'};
   headers['X-PPC-Admin']='1';
   if(path==='anmeldung/abschluss'&&el('remember').checked)headers['X-PPC-Remember']='1';
   if(approval)headers['PPC-Bestaetigung']=approval;
   const response = await fetch('/api/v1/'+path,{method:body?'POST':'GET',headers,
     body:JSON.stringify(body),cache:'no-store',credentials:'same-origin',mode:'same-origin',
     redirect:'error',signal:AbortSignal.timeout(15000)});
   if (!response.ok) {
     const err=new Error('API');err.status=response.status;
     if(path.startsWith('catalog/'))err.catalog=true;
     throw err;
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
       403:t('Keine Berechtigung.','Access denied.'),409:e.catalog?t('Konflikt. Nummer, Hersteller, MPN, Lieferant, Charge, GTIN und Version prüfen.','Conflict. Check SKU, maker, MPN, supplier, batch, GTIN and revision.'):!panel.hidden?t('Version geändert. Seite neu laden.','Revision changed. Reload the page.'):!el('jobs').hidden?t('Auftragsstatus geändert. Bitte aktualisieren.','Job status changed. Refresh the list.'):t('Konflikt. Artikeldaten prüfen.','Conflict. Check product data.'),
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
 // Everything that waits for an admin, visible above every page.
 async function warnings(){
   const box=el('warnings'),{punkte}=await api('offene-punkte');
   const list=box.querySelector('div');list.replaceChildren();
   const priority={dringend:t('Dringend','Urgent'),kritisch:t('Kritisch','Critical')};
   const pressing=punkte.filter(p=>priority[p.prioritaet]).length;
   box.hidden=!punkte.length;
   box.querySelector('summary').textContent=(pressing?'⚠ ':'')+t('Offene Punkte','Open tasks')+': '+punkte.length;
   for(const p of punkte){
     const card=add(list,'article','');
     add(card,'b',p.nummer+(priority[p.prioritaet]?' · '+priority[p.prioritaet]:''));
     add(card,'p',p.satz);
     if(p.frist)add(card,'p',t('Frist ','Deadline ')+date(p.frist));
     if(p.ticket){
       const line=add(card,'p','Ticket ');
       if(p.ticket_link){const link=add(line,'a',p.ticket);link.href=p.ticket_link;link.rel='noreferrer';link.target='_blank';}
       else line.append(p.ticket);
     }
   }
 }
 async function resume(){
     const me=await api('ich');el('access').hidden=true;el('session').hidden=false;canRetry=me.hoechste_stufe>=2;el('jobs').hidden=true;
     el('users').hidden=true;el('products').hidden=false;
     el('status').textContent=me.name+t(' · Stufe ',' · Level ')+me.hoechste_stufe;
     // A failure here must not stop the page behind it.
     await warnings().catch(()=>{});
     const view=new URLSearchParams(location.search).get('view');
     canPublish=me.hoechste_stufe>=3;
     el('customers').hidden=el('editFromList').hidden=el('manage').hidden=el('templates').hidden=el('delivery').hidden=!canRetry||!me.lab;
     panel.hidden=true;
     if(me.lab&&canRetry&&['templates','delivery'].includes(view))await studio(view);
     if(view==='customers'&&canRetry&&me.lab)await customerPage();
     if(view==='manage'&&canRetry&&me.lab)await catalogue();
     if(view==='catalog')await list();
     if(view==='people'){await people();}
     if(view==='queue'){monitorUntil=Date.now()+120000;el('products').hidden=true;el('jobs').hidden=false;await jobs();}
 }
 // German and English are written side by side in every call of t. Further languages come from
 // sprachen.js (generated from sprachen/admin/*.json) and use the English text as key.
 const requested=new URLSearchParams(location.search).get('lang')||'de';
 const extra=Object.hasOwn(ADMIN_SPRACHEN,requested)?ADMIN_SPRACHEN[requested]:null;
 const en=requested!=='de';
 const locale=extra?requested:en?'en-GB':'de-AT';
 const t=(de,english)=>en?extra?.texts[english]??english:de;
 for(const [code,{name}] of Object.entries(ADMIN_SPRACHEN)){
   const option=new Option(name,code);option.lang=code;el('language').add(option);
 }
 el('language').value=extra||!en?requested:'en';
 el('language').onchange=()=>{
   const address=new URL(location.href);address.searchParams.set('lang',el('language').value);location.href=address.href;
 };
 const templates={confirmation:t('Bestellbestätigung','Order confirmation'),invoice:t('Rechnung','Invoice'),correction:t('Korrektur','Correction'),withdrawal:t('Rücktritt','Withdrawal')};
 for(const [key,name] of Object.entries(templates))el('mailKind').add(new Option(name,key));
 let lastActivity=Date.now();
 for(const event of ['keydown','pointerdown','wheel'])document.addEventListener(event,e=>{
   if(!e.isTrusted||document.hidden||el('session').hidden||Date.now()-lastActivity<300000)return;
   lastActivity=Date.now();
   api('ich').catch(()=>{});
 },{passive:true});
 const labels={
 'Auf diesem privaten PC angemeldet bleiben (max. 12 Stunden, 2 Stunden Leerlauf)':'Stay signed in on this private PC (up to 12 hours, 2 hours idle)',
 'Vorlagen':'Templates','Versand':'Delivery',
 'PDF mit Mailpit prüfen':'Check PDF with Mailpit',
 'M-Con · Testvorlage':'M-Con · Test template','Mailtest ohne Zustellung':'Test mail without delivery',
 'Testauftrag mit Fehler starten':'Create a failing test job','Warteschlange':'Queue','Hintergrundaufträge':'Background jobs','Aktualisieren':'Refresh',
 'Offene Punkte zuerst. Unklare Zustellungen müssen vor einer Wiederholung abgeglichen werden.':'Open items first. Reconcile uncertain deliveries before retrying.',
 'Administration':'Administration','PPC · INTERN':'PPC · INTERNAL','Kontokennung':'Account ID','Mit Passkey anmelden':'Sign in with a passkey',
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
   document.documentElement.lang=extra?requested:'en';
   const tree=document.createTreeWalker(document.querySelector('main'),NodeFilter.SHOW_TEXT);
   while(tree.nextNode()){
     const node=tree.currentNode;
     if(Object.hasOwn(labels,node.data.trim())){const english=labels[node.data.trim()];node.data=extra?.texts[english]??english;}
   }
   el('label').placeholder=t('z. B. Büro','e.g. Office');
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
 const date=value=>new Date(value).toLocaleString(locale);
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
 el('manage').textContent=t('Artikelpflege','Product editor');
 el('editFromList').textContent=t('Artikel und Stammdaten bearbeiten','Edit products and master data');
 el('editFromList').onclick=el('manage').onclick=()=>run(()=>catalogue());
 const priceLabel=cents=>(cents/100).toLocaleString(extra?locale:en?'en-IE':'de-AT',{style:'currency',currency:'EUR'});
 const productStates={active:t('Freigegeben','Released'),draft:t('Entwurf','Draft'),locked:t('Gesperrt','Locked'),archived:t('Archiviert','Archived')};
 function decimal(value,digits){
   const parts=value.trim().replace(',','.').split('.');
   if(parts.length>2||!/^\d+$/.test(parts[0])||(parts[1]||'').length>digits||!/^[0-9]*$/.test(parts[1]||''))throw {status:400};
   return Number(parts[0]+(parts[1]||'').padEnd(digits,'0'));
 }
 function formatAttributes(values){return Object.entries(values||{}).map(([k,v])=>k+'='+v).join('\n');}
 function attributeEditor(parent,id,title,values){
   const area=add(add(parent,'label',title+' · '+t('eine Zeile pro Merkmal','one attribute per line')),'textarea','');
   area.id=id;area.rows=3;area.placeholder='RAM_GB=16\nCPU=Intel';area.value=formatAttributes(values);
   return {area,read(){
     const attrs=Object.create(null);
     for(const line of area.value.split('\n').filter(x=>x.trim())){
       const pos=line.indexOf('='),key=line.slice(0,pos).trim(),value=line.slice(pos+1).trim();
       if(pos<=0||!key||!value||Object.hasOwn(attrs,key)){area.focus();throw {status:400};}
       attrs[key]=value;
     }
     return attrs;
   }};
 }
 function groupSettings(parent,prefix){
   const box=add(parent,'fieldset','');
   add(box,'legend',t('Vererbung und automatische Zuordnung','Inheritance and automatic membership'));
   const attrs=attributeEditor(box,prefix+'Defaults',t('Öffentliche Vorgaben im Hauptpfad','Public primary path defaults'));
   const enabled=field(box,prefix+'Auto',t('Automatische Zuordnung aktivieren','Enable dynamic membership'));enabled.type='checkbox';
   const conditions=grid(box);
   const key=field(conditions,prefix+'Key',t('Merkmal, z. B. RAM_GB','Attribute, e.g. RAM_GB'));
   const mode=field(conditions,prefix+'Mode',t('Vergleich','Comparison'),{eq:t('Gleich','Equals'),min:t('Mindestens (Ganzzahl)','At least (integer)')});
   const value=field(conditions,prefix+'Value',t('Wert','Value'));
   const ceiling=field(conditions,prefix+'Price',t('Höchstpreis brutto EUR','Maximum gross EUR'));
   const available=field(conditions,prefix+'Available',t('Nur verfügbar','In stock only'));available.type='checkbox';
   enabled.onchange=()=>{conditions.hidden=!enabled.checked;};enabled.onchange();
   return {box,load({defaults,rule}){
     attrs.area.value=formatAttributes(defaults);enabled.checked=!!rule;enabled.onchange();
     key.value=rule?.key||'';value.value=rule?.value||'';mode.value=rule?.minimum?'min':'eq';
     ceiling.value=rule?.ceiling?rule.ceiling/100:'';available.checked=!!rule?.available;
   },read(){
     return {defaults:attrs.read(),rule:enabled.checked?{key:key.value.trim(),value:value.value.trim(),minimum:mode.value==='min',ceiling:decimal(ceiling.value||'0',2),available:available.checked}:null};
   }};
 }
 function grid(parent){const box=add(parent,'div','');box.className='editorGrid';return box;}
 async function catalogue(selected='',copy=false){
   rememberView('manage');
   for(const name of ['jobs','users','products'])el(name).hidden=true;
   panel.replaceChildren();panel.hidden=false;
   const data=await api('catalog');
   el('status').textContent=t('Artikelpflege · Testbetrieb','Product editor · Simulation');
   const numbers=new Map(data.registry.map(r=>[r.kind+':'+r.key,r.code]));
   for(const kind of ['maker','supplier','group'])for(const m of data[kind+'s'])m.code=numbers.get(kind+':'+m.id);
   const item=data.items.find(x=>x.number===selected);
   if(selected)return editProduct(data,item,copy);
   add(panel,'h2',t('Sortiment','Assortment')+' · '+data.items.length);
   const names={maker:t('Hersteller','Manufacturer'),group:t('Warengruppe','Product group'),supplier:t('Lieferant','Supplier')};
   const types={...names,customer:t('Kundenreferenz','Customer reference'),article:t('Artikel','Product')};
   const registry=add(panel,'details','');
   add(registry,'summary',t('Nummernregister','Number register')+' · '+data.registry.length);
   const term=field(registry,'regSearch',t('Nummer oder Name','Number or name'));
   const results=add(registry,'div','');
   term.oninput=()=>{
     results.replaceChildren();
     for(const r of data.registry){
       const line=[r.code,types[r.kind],r.name,r.key===r.code?'':r.key].filter(Boolean).join(' · ');
       if(line.toLowerCase().includes(term.value.toLowerCase()))add(results,'p',line);
     }
   };term.oninput();
   const missing=Object.keys(names).filter(k=>!data[k+'s'].length);
   const summary=Object.entries(names).map(([k,label])=>label+' · '+data[k+'s'].length).join('   |   ');
   add(panel,'p',summary).id='masterCounts';
   const master=add(panel,'details','');
   master.open=!!missing.length;
   add(master,'summary',t('Stammdaten anlegen und prüfen','Create and review master data'));
   const form=add(master,'form','');
   const kind=field(form,'mKind',t('Typ','Type'),data.legacy?{...names,customer:types.customer}:names);
   if(missing.length)kind.value=missing[0];
   const box=grid(form);
   const name=field(box,'mName','Name');
   const note=add(box,'p','');
   const parentOptions=Object.fromEntries(data.groups.map(g=>[g.id,data.paths[g.id]+' · '+g.code]));
   const primary=field(box,'mPrimary',t('Hauptpfad über','Primary parent'),{'':t('Oberste Ebene','Top level'),...parentOptions});
   const other=field(box,'mOther',t('Weitere Obergruppen','Additional parents'),parentOptions);other.multiple=true;other.selectedIndex=-1;
   const parents=(first,rest)=>[first.value,...Array.from(rest.selectedOptions,o=>o.value).filter(x=>x!==first.value)].filter(Boolean);
   const settings=groupSettings(form,'m');
   const country=field(box,'mCountry',t('Herstellerland · 2 Buchstaben','Manufacturer country · 2 letters'));
   country.placeholder=t('z. B. AT, DE, TW','e.g. AT, DE, TW');country.maxLength=2;
   const markup=field(box,'mMarkup',t('Aufschlag %','Markup %'));markup.value='20';
   const minimum=field(box,'mMin',t('Mindestaufschlag %','Minimum markup %'));minimum.value='10';
   const reason=field(box,'mWhy',t('Begründung','Reason'));
   reason.value=t('Stammdaten anlegen','Create master data');
   const feedback=add(form,'p','');feedback.id='mFeedback';feedback.setAttribute('role','status');
   kind.onchange=()=>{
     name.maxLength=kind.value==='customer'?100:180;
     note.textContent=kind.value==='customer'?t('Externe Kundennummer angeben. Es entsteht kein Benutzerkonto.','Enter an external customer reference. This does not create a login.'):t('Nummer wird beim Speichern vergeben.','Number assigned on save.');
     settings.box.hidden=primary.parentNode.hidden=other.parentNode.hidden=kind.value!=='group';
     country.parentNode.hidden=kind.value!=='maker';
     markup.parentNode.hidden=minimum.parentNode.hidden=kind.value!=='group';
     feedback.textContent='';
   };kind.onchange();
   const submit=add(form,'button',t('Anlegen','Create'));submit.id='mSave';
   form.onsubmit=e=>{
     e.preventDefault();
     run(async()=>{
       const type=kind.value,title=name.value.trim(),land=country.value.trim().toUpperCase();
       const report=(msg,input)=>{
         feedback.textContent=el('status').textContent=msg;
         input.focus();feedback.scrollIntoView({block:'nearest'});
       };
       if(!title)return report(t('Bitte einen Namen eingeben.','Enter a name.'),name);
       if(type==='maker'&&!/^[A-Z]{2}$/.test(land))return report(t('Bitte das Herstellerland mit zwei Buchstaben angeben.','Enter a two-letter manufacturer country code.'),country);
       if(!reason.value.trim())return report(t('Bitte eine Begründung eingeben.','Enter a reason.'),reason);
       if(type==='group'&&!primary.value&&other.selectedOptions.length)return report(t('Hauptpfad wählen.','Select primary parent.'),primary);
       const payload={...(type==='group'?settings.read():{}),kind:type,id:'',parents:type==='group'?parents(primary,other):[],name:title,country:land,markup:0,minimum:0,reason:reason.value.trim()};
       if(type==='group')for(const [field,input] of [['markup',markup],['minimum',minimum]]){
         try{payload[field]=decimal(input.value,2);if(payload[field]>100000)throw Error();}
         catch{return report(t('0 bis 1000 %, maximal zwei Nachkommastellen.','0 to 1000%, up to two decimals.'),input);}
       }
       feedback.textContent=t('Speichern …','Saving …');
       let key;try{key=(await api('catalog/master',payload)).id;}
       catch(err){
         if(err.status===401)throw err;
         return report(t('Nicht bestätigt. Liste neu laden und ID prüfen. HTTP ','Unconfirmed. Reload the list and check the ID. HTTP ')+(err.status||'–'),name);
       }
       const saved=t('Gespeichert · ','Saved · ')+types[type]+' · '+title+' ('+key+')';
       await catalogue();
       el('mKind').closest('details').open=true;
       el('status').textContent=el('mFeedback').textContent=saved;
       el('masterCounts').scrollIntoView({block:'nearest'});
     });
   };
   for(const [key,title] of Object.entries(names)){
     add(master,'h3',title+(key==='group'?t(' · Aufschlag / Minimum (%) / Rundung · neu Cent',' · Markup / minimum (%) / rounding · new groups use cents'):''));
     for(const m of data[key+'s'])add(master,'p',[m.code,key==='group'?data.paths[m.id]:m.name,key==='group'?m.info.split('/').map((x,i)=>i<2?x/100:x).join(' / '):m.info].filter(Boolean).join(' · '));
   }
   if(data.groups.length){
     const tree=add(panel,'details','');
     add(tree,'summary',t('Hierarchie bearbeiten','Edit hierarchy'));
     const child=field(tree,'treeChild',t('Warengruppe','Group'),parentOptions);
     const first=field(tree,'treeMain',t('Hauptpfad über','Primary parent'),{'':t('Oberste Ebene','Top level'),...parentOptions});
     const more=field(tree,'treeMore',t('Weitere Obergruppen','Additional parents'),parentOptions);
     more.multiple=true;const settings=groupSettings(tree,'tree');
     child.onchange=()=>{
       settings.load(data.settings[child.value]);
       const current=data.edges.filter(([id])=>id===child.value).map(x=>x[1]);
       first.value=current[0]||'';
       for(const opt of more.options)opt.selected=current.slice(1).includes(opt.value);
     };child.onchange();
     const why=field(tree,'treeReason',t('Begründung','Reason'));
     const status=add(tree,'p','');status.id='treeStatus';
     action(tree,'treeSave',t('Zuordnung speichern','Save hierarchy'),async()=>{
       if(!why.value.trim()||(!first.value&&more.selectedOptions.length)){status.textContent=t('Begründung und Hauptpfad prüfen.','Check reason and primary parent.');return;}
       try{await api('catalog/master',{...settings.read(),kind:'parents',id:child.value,name:'Hierarchy',parents:parents(first,more),reason:why.value.trim(),country:'',markup:0,minimum:0});}
       catch(err){if(err.status!==409)throw err;status.textContent=el('status').textContent=t('Zyklus oder aktive Artikel im Teilbaum.','Cycle or active products in subtree.');return;}
       await catalogue();el('status').textContent=t('Hierarchie gespeichert.','Hierarchy saved.');
     });
   }
   if(data.makers.length&&data.groups.length&&data.suppliers.length){
     action(panel,'createProduct',t('Artikel anlegen','New product'),()=>catalogue('new'));
     importProducts(data);
   }else add(panel,'p',t('Zuerst Hersteller, Warengruppe und Lieferant anlegen.','First create a manufacturer, group and supplier.'));
   const search=field(panel,'pSearch',t('Suche · letzte 1.000 Artikel','Search · latest 1,000 products'));
   const list=add(panel,'div','');
   search.oninput=()=>{
     list.replaceChildren();
     for(const x of data.items.filter(x=>[x.name,x.number,x.data.mpn,x.data.batch,x.data.gtin,productStates[x.state]].join(' ').toLowerCase().includes(search.value.toLowerCase()))){
       const row=add(list,'article','');
       add(row,'strong',x.number+' · '+productStates[x.state]+' · v'+x.revision);
       if(x.data.mpn)add(row,'p',[x.data.mpn,x.data.supplier,x.data.batch].filter(Boolean).join(' · '));
       add(row,'h3',x.name+(x.gross?' · '+priceLabel(x.gross):''));
       const nav=add(row,'nav','');
       action(nav,'open'+x.number,t('Öffnen','Open'),()=>catalogue(x.number));
       action(nav,'copy'+x.number,t('Kopieren','Duplicate'),()=>catalogue(x.number,true));
     }
     if(!list.children.length)add(list,'p',t('Keine passenden Artikel.','No matching products.'));
   };search.oninput();
 }
 async function editProduct(data,item,copy=false,seed={}){
   panel.replaceChildren();
   action(panel,'pBack',t('← Sortiment','← Assortment'),()=>catalogue());
   const info=item?await api('catalog/history',{number:item.number,base:item.revision,reason:''}):{};
   if(item&&item.revision!==(info.history[0]?.revision||0))throw {status:409};
   const values={...item?.data,...seed};
   if(copy){item=null;values.number=values.batch='';}
   const base=item?.revision||0;
   add(panel,'h2',item?item.number+' · '+productStates[item.state]+' · v'+base:t('Neuer Artikel','New product'));
   add(panel,'p',t('Herstellerartikelnummer (MPN) erforderlich. Charge optional. Für die Freigabe mindestens ein Stück eintragen. Speichern nimmt die bisherige Fassung aus dem Shop.','Enter the manufacturer part number (MPN). Batch is optional. Release requires at least one unit. Saving removes the current listing.'));
   const body=add(panel,'fieldset','');
   const box=grid(body),inputs={};
   for(const [key,label] of Object.entries(productLabels)){
     let input;
     if(['description','specs'].includes(key)){
       input=add(add(box,'label',label),'textarea','');input.id='p'+key;input.rows=4;
     }else{
       const list=data[key+'s'];
       input=field(box,'p'+key,label,list?Object.fromEntries(list.map(m=>[m.id,(key==='group'?data.paths[m.id]:m.name)+' · '+m.code])):null);
     }
     if(values[key]!=null)input.value=key==='cost'?values.cost/10000:values[key];
     inputs[key]=input;
   }
   inputs.number.readOnly=!!item;
   inputs.number.placeholder=t('Leer lassen für automatische Nummer','Leave blank for automatic number');
   const extras=field(body,'pExtra',t('Weitere Warengruppen','Additional groups'),Object.fromEntries(data.groups.map(m=>[m.id,data.paths[m.id]+' · '+m.code])));
   extras.multiple=true;
   for(const opt of extras.options)opt.selected=(values.extra||[]).includes(opt.value);
   inputs.group.onchange=()=>{for(const opt of extras.options){opt.disabled=opt.value===inputs.group.value;if(opt.disabled)opt.selected=false;}};
   inputs.group.onchange();
   let image=info.image||'';
   const preview=add(body,'img','');preview.width=240;
   function show(){preview.hidden=!image;preview.src=image?'data:image/jpeg;base64,'+image.replaceAll('-','+').replaceAll('_','/'):'data:,';}
   show();
   const features=attributeEditor(body,'pFeatures',t('Öffentliche Merkmale','Public attributes'),values.features);
   if(base)add(body,'pre',formatAttributes(values.resolved));
   const photo=field(body,'pImage',t('Produktbild · JPEG/PNG bis 5 MB','Photo · JPEG/PNG up to 5 MB'));
   photo.type='file';photo.accept='image/jpeg,image/png';
   const remove=field(body,'pRemove',t('Bild entfernen','Remove photo'));remove.type='checkbox';
   photo.onchange=()=>run(async()=>{
     const file=photo.files[0];if(!file)return;
     if(file.size>5000000||!['image/png','image/jpeg'].includes(file.type))throw {status:400};
     const pic=await createImageBitmap(file);
     const canvas=document.createElement('canvas');canvas.width=canvas.height=400;
     const c=canvas.getContext('2d');c.fillStyle='white';c.fillRect(0,0,400,400);
     const scale=400/Math.max(pic.width,pic.height),w=pic.width*scale,h=pic.height*scale;
     c.drawImage(pic,(400-w)/2,(400-h)/2,w,h);pic.close();
     for(const q of [.85,.65,.45,.25]){
       const blob=await new Promise(resolve=>canvas.toBlob(resolve,'image/jpeg',q));
       if(blob.size<=32000){image=enc(await blob.arrayBuffer());remove.checked=false;show();dirty();el('status').textContent=t('Bild vorbereitet','Image ready');return;}
     }
     throw {status:400};
   });
   const why=field(panel,'pReason',t('Begründung','Reason'));
   if(base)add(panel,'h3',t('Gespeicherter Bruttopreis inkl. 20 % USt. · ','Saved price incl. 20% VAT · ')+priceLabel(item.gross));
   if(item?.state==='active'){
     const link=add(panel,'a',t('Im Shop ansehen · Aktualisierung ca. 15 s','View in store · refresh about 15 s'));
     link.href='https://shoplab.ppc.at/?sku='+item.number;link.target='_blank';link.rel='noreferrer';
     add(panel,'span',' · ');
     const lan=add(panel,'a',t('Im Büronetz öffnen','Open on office LAN'));
     lan.href='https://shoplab.ppc.at:18443/?sku='+item.number;lan.target='_blank';lan.rel='noreferrer';
   }
   const controls=add(panel,'div','');
   const dirty=()=>{controls.hidden=true;};
   body.oninput=dirty;
   if(item?.state==='archived'){body.disabled=true;why.parentNode.hidden=true;}
   else{
     const change=async(op,product)=>{
       let number=product?.number??item.number;
       const payload={number,base,reason:why.value.trim(),product,existing:!!item};
       if(!payload.reason)throw {status:400};
       if(op==='publish'){
         if(!el('external').checked)throw {status:400};
         await approve({...payload,gross:item.gross,external:true},'catalog/publish');
       }else{
         if(op==='save'&&!item&&data.items.some(x=>x.number===number))throw {status:409};
         if((op==='archive'||(op==='save'&&item?.state==='active'))&&!confirm(t('Artikel aus dem Shop entfernen? Archivierung ist endgültig.','Remove the product from the store? Archiving is permanent.')))return;
         number=(await api('catalog/'+op,payload)).number;
       }
       await catalogue(number);
     };
     action(panel,'pSave',t('Als Entwurf speichern und Preis berechnen','Save draft and calculate price'),async()=>{
       const product=Object.fromEntries(Object.entries(inputs).map(([k,v])=>[k,v.value.trim()]));
       product.features=features.read();product.extra=Array.from(extras.selectedOptions,o=>o.value);product.cost=decimal(product.cost,4);product.quantity=decimal(product.quantity,0);product.image=remove.checked?'':image;
       await change('save',product);
     });
     if(base){
       if(item.state==='draft'&&canPublish&&values.quantity>0){
         field(controls,'external',t('Externen Bestand für fehlende Lagerregeln zulassen. Bild und Produkttexte öffentlich anzeigen.','Allow external stock for missing warehouse rules. Publish photo and product text.')).type='checkbox';
         action(controls,'pPublish',t('Mit Passkey freigeben','Release with passkey'),()=>change('publish'));
       }
       if(item.state!=='locked')action(controls,'pLock',t('Sperren','Lock'),()=>change('lock'));
       action(controls,'pArchive',t('Endgültig archivieren','Archive permanently'),()=>change('archive'));
     }
   }
   if(base){
     add(panel,'h3',t('Verlauf','History'));
     for(const h of info.history)add(panel,'p','v'+h.revision+' · '+productStates[h.state]+' · '+priceLabel(h.gross)+' · '+h.actor+' · '+h.date+' · '+h.reason);
   }
   panel.scrollIntoView();
 }
 const productLabels={number:t('Artikelnummer · A-123456','SKU · A-123456'),name:'Name',maker:t('Hersteller','Manufacturer'),group:t('Hauptwarengruppe','Primary group'),mpn:t('Herstellerartikelnummer (MPN)','Manufacturer part number (MPN)'),batch:t('Chargennummer (optional)','Batch number (optional)'),gtin:'GTIN',description:t('Beschreibung','Description'),specs:t('Technische Daten','Specifications'),variant:t('Variante','Variant'),supplier:t('Lieferant','Supplier'),cost:t('EK netto · EUR','Net cost · EUR'),quantity:t('Externer Testbestand','External test units')};
 el('customers').textContent=t('Kunden','Customers');
 el('customers').onclick=()=>run(()=>customerPage());
 const directStates={draft:t('Entwurf','Draft'),approved:t('Rechnung freigegeben','Invoice approved'),locked:t('Gesperrt','Locked')};
 async function directPage(data,selected){
   const customer=data.list.find(c=>c.id===selected);
   add(panel,'h2',t('Direktkunden','Direct customers')+' · '+data.list.length);
   add(panel,'p',t('Testbetrieb · Nur erfundene Daten mit .invalid verwenden. Einladungen nur persönlich. Keine echten Bestellungen.','Simulation · Use fictional data ending in .invalid. Hand invitations over in person. No real orders.'));
   if(!selected){
     action(panel,'newDirect',t('Kunden anlegen','New customer'),()=>customerPage('','new'));
     const q=field(panel,'directSearch',t('Nummer, Name, UID oder Kontakt','Number, name, VAT ID or contact'));
     const list=add(panel,'div','');
     q.oninput=()=>{
       list.replaceChildren();
       for(const c of data.list){
         const p=c.data;
         if(![c.id,p.name,p.uid,...p.contacts.flatMap(x=>[x.name,x.email])].join(' ').toLowerCase().includes(q.value.toLowerCase()))continue;
         const card=add(list,'article','');
         add(card,'strong',c.id+' · '+directStates[c.state]);
         add(card,'h3',p.name);
         add(card,'p',p.contacts[0].email+' · '+p.terms+t(' Tage',' days')+' · '+priceLabel(Number(p.limit)));
         action(card,'edit-'+c.id,t('Öffnen','Open'),()=>customerPage('',c.id));
       }
       if(!list.children.length)add(list,'p',t('Keine passenden Direktkunden.','No matching customers.'));
     };q.oninput();return;
   }
   if(selected!=='new'&&!customer)throw {status:409};
   const p=customer?.data||{terms:14,discount:0,early:0,days:0,limit:'0',contacts:[{}],addresses:[{kind:'billing',country:'AT'}],rates:[]};
   action(panel,'dBack',t('← Kundenliste','← Customer list'),()=>customerPage());
   add(panel,'h3',customer?customer.id+' · '+directStates[customer.state]+' · v'+customer.revision:t('Neue Kundennummer beim Speichern','Customer number assigned on save'));
   const fields=add(panel,'fieldset','');
   const input=(parent,id,label,value,options)=>{
     const x=field(parent,id,label,options);x.value=value??'';return x;
   };
   const head=grid(fields);
   const name=input(head,'dName',t('Firma oder Name','Company or name'),p.name);
   const uid=input(head,'dUid',t('UID (optional)','VAT ID (optional)'),p.uid);
   function repeat(key,title,button,schema,max){
     add(fields,'h3',title);
     const area=add(fields,'div','');let seq=0;
     function append(row){
       const box=add(area,'article','');const g=grid(box);
       const inputs={};
       for(const [k,label,options] of schema)inputs[k]=input(g,key+seq+k,label,row[k],options);
       box.read=()=>Object.fromEntries(Object.entries(inputs).map(([k,x])=>[k,x.value.trim()]));
       const del=add(box,'button',t('Entfernen','Remove'));del.onclick=()=>{box.remove();fields.dispatchEvent(new Event('input'));};
       seq++;
     }
     p[key].forEach(append);
     const plus=add(fields,'button',button);plus.id='add'+key;plus.onclick=()=>{
       if(area.children.length<max){append({kind:'shipping',country:'AT'});fields.dispatchEvent(new Event('input'));}
     };
     return ()=>Array.from(area.children,box=>box.read());
   }
   const contacts=repeat('contacts',t('Ansprechpartner','Contacts'),t('Kontakt hinzufügen','Add contact'),[['name','Name'],['email','E-Mail · .invalid']],12);
   const addresses=repeat('addresses',t('Adressen','Addresses'),t('Adresse hinzufügen','Add address'),[
     ['kind',t('Verwendung','Use'),{billing:t('Rechnung','Billing'),shipping:t('Lieferung','Shipping')}],['street',t('Straße und Hausnummer','Street address')],['zip',t('PLZ','Postal code')],['city',t('Ort','City')],['country',t('Land · AT, DE …','Country · AT, DE …')]],12);
   add(fields,'h3',t('Konditionen für Rechnungskauf','Invoice terms'));
   const terms=grid(fields);
   const days=input(terms,'dTerms',t('Zahlungsziel in Tagen','Payment term in days'),p.terms);
   const limit=input(terms,'dLimit',t('Kreditlimit brutto EUR','Gross credit limit EUR'),Number(p.limit)/100);
   const discount=input(terms,'dDiscount',t('Rabatt %','Discount %'),p.discount/100);
   const early=input(terms,'dEarly',t('Skonto %','Early payment discount %'),p.early/100);
   const until=input(terms,'dDays',t('Skontofrist in Tagen','Discount period in days'),p.days);
   const rates=repeat('rates',t('Individuelle Nettopreise','Individual net prices'),t('Artikelpreis hinzufügen','Add product price'),[['sku',t('Artikelnummer','SKU')],['net','EUR']],50);
   p.rates.forEach((v,i)=>{el('rates'+i+'net').value=Number(v.net)/100;});
   add(panel,'p',t('Speichern setzt den Kunden auf Entwurf. Die Testfreigabe gilt nur für die bestätigte Version und erfordert ein positives Limit.','Saving returns the customer to draft. Test approval requires a positive limit and covers only the confirmed version.'));
   const why=field(panel,'dWhy',t('Begründung','Reason'));
   const feedback=add(panel,'p','');feedback.id='dFeedback';feedback.setAttribute('role','status');
   const controls=add(panel,'nav','');
   fields.oninput=()=>{controls.hidden=true;};
   async function change(op){
     const error=message=>{feedback.textContent=el('status').textContent=message;feedback.scrollIntoView({block:'nearest'});};
     if(!why.value.trim())return error(t('Bitte eine Begründung angeben.','Enter a reason.'));
     const payload={id:customer?.id||'',base:customer?.revision||0,reason:why.value.trim()};
     try{
       if(op==='save'){
         const profile={name:name.value.trim(),uid:uid.value.trim().toUpperCase(),contacts:contacts(),addresses:addresses(),terms:decimal(days.value,0),limit:String(decimal(limit.value,2)),discount:decimal(discount.value,2),early:decimal(early.value,2),days:decimal(until.value,0),rates:rates().map(r=>({...r,net:String(decimal(r.net,2))}))};
         if(!profile.contacts.length||profile.contacts.some(c=>!c.name||!c.email.toLowerCase().endsWith('.invalid')))return error(t('Mindestens einen Kontakt mit Name und .invalid-Adresse angeben.','Provide at least one named contact with an .invalid address.'));
         if(!profile.addresses.some(a=>a.kind==='billing'))return error(t('Eine Rechnungsadresse ist erforderlich.','A billing address is required.'));
         for(const address of profile.addresses)address.country=address.country.toUpperCase();
         if(profile.days>profile.terms||Boolean(profile.early)!==Boolean(profile.days))return error(t('Skonto und Frist gemeinsam angeben. Die Frist darf das Zahlungsziel nicht überschreiten.','Enter both discount and period. The period cannot exceed the payment term.'));
         payload.profile=profile;
       }
       const result=op==='release'?await approve(payload,'customers/release'):await api('customers/'+op,payload);
       await customerPage(t('Gespeichert · ','Saved · ')+result.id+' · '+directStates[result.state],result.id);
     }catch(e){
       if(e.status===409)return error(t('Konflikt. E-Mail, UID, Limit und aktuelle Version prüfen.','Conflict. Check email, VAT ID, limit and current version.'));
       if(e.status===400)return error(t('Bitte Name, Adressen, Konditionen und Artikelnummern prüfen.','Check name, addresses, terms and SKUs.'));
       throw e;
     }
   }
   action(panel,'dSave',t('Als Entwurf speichern','Save draft'),()=>change('save'));
   if(customer){
     if(canPublish&&customer.state==='approved'){
       const access=add(controls,'section','');
       add(access,'h3',t('Persönliche Einladung','Personal invitation'));
       add(access,'p',t('Nur für Testkontakte. Ein neuer Code ersetzt den offenen Code. Bestehende Passkeys bleiben geschützt.','Test contacts only. A new code replaces the pending code. Existing passkeys are protected.'));
       const link=add(access,'a','https://shoplab.ppc.at/#account');link.href=link.textContent;link.target='_blank';link.rel='noreferrer';
       const output=add(access,'div','');
       p.contacts.forEach(({name,email},contact)=>action(access,'invite-'+contact,t('Einladen','Invite')+' · '+name+' · '+email,async()=>{
         output.replaceChildren();
         if(!why.value.trim()){feedback.textContent=t('Bitte eine Begründung angeben.','Enter a reason.');return;}
         try{
           const {code}=await approve({id:customer.id,base:customer.revision,reason:why.value.trim(),contact},'customers/invite');
           const box=field(output,'inviteCode',t('Einmalcode für ','One-time code for ')+email+t(' · 24 Stunden gültig. Persönlich übergeben.',' · Valid for 24 hours. Hand over in person.'));
           box.readOnly=true;box.value=code;box.select();
           action(output,'hideCode',t('Ausblenden','Hide'),()=>output.replaceChildren());
           setTimeout(()=>box.closest('label')?.remove(),120000);
         }catch(e){
           if(e.status!==409)throw e;
           feedback.textContent=t('Passkey bereits vorhanden oder Fassung veraltet.','Passkey already registered or revision out of date.');
         }
       }));
     }
     if(canPublish&&customer.state==='draft'&&p.limit!=='0')action(controls,'dRelease',t('Rechnung mit Passkey freigeben','Approve invoices with passkey'),()=>change('release'));
     if(customer.state!=='locked')action(controls,'dLock',t('Sperren','Lock'),()=>change('lock'));
     add(panel,'h3',t('Verlauf · letzte 100 Vorgänge im Shop','History · last 100 shop changes'));
     const orders=(data.orders||[]).filter(o=>o.customer===customer.id);
     if(orders.length){
       add(panel,'h4',t('Testbestellungen · letzte 100 im Shop','Test orders · latest 100 in shop'));
       for(const order of orders)add(panel,'p',order.number+' · '+priceLabel(order.gross)+' · '+order.date);
     }
     for(const v of data.history.filter(v=>v.id===customer.id))add(panel,'p','v'+v.revision+' · '+directStates[v.state]+' · '+v.date+' · '+v.actor+' · '+v.reason);
   }
   panel.scrollIntoView();
 }
 async function customerPage(message='',selected=''){
   rememberView('customers');
   for(const name of ['jobs','users','products'])el(name).hidden=true;
   panel.replaceChildren();panel.hidden=false;
   const data=await api('customers');
   if(data.direct){el('status').textContent=message||t('Direktkunden · Testbetrieb','Direct customers · Simulation');return directPage(data,selected);}
   const labels={customers:t('Kunden','Customers'),addresses:t('Adressen','Addresses'),balances:t('Offene Posten','Open items'),contracts:t('Verträge','Contracts')};
   const names={customers:'kunden',addresses:'adressen',balances:'offene-posten',contracts:'vertraege'};
   const sums=amounts=>Object.entries(amounts).map(([currency,value])=>currency+' '+(BigInt(value)/100n).toString()+t(',','.')+value.padStart(3,'0').slice(-2)).join(' · ')||'—';
   const report=s=>Object.entries(s.counts).map(([k,n])=>labels[k]+' '+n).join(' · ')+' · '+sums(s.totals);
   el('status').textContent=message||t('Kunden · Testbetrieb','Customers · Simulation');
   add(panel,'h2',t('Bestandskunden','Existing customers')+' · '+data.list.length);
   add(panel,'p',t('Nur erfundene Daten mit E-Mail-Endung .invalid. Kein Onlinezugang, keine Buchung, kein Versand.','Use fictional data with .invalid emails only. No account access, postings or delivery.'));
   function show(parent,record,id){
     const x=record.customers;
     const card=add(parent,'details','');
     add(card,'summary',[id,x.kundennummer,x.firma||x.ansprechperson,sums(record.totals)].filter(Boolean).join(' · '));
     add(card,'p',x.gesperrt==='ja'?t('Gesperrt','Blocked'):t('Keine Quellsperre · Onlinezugang aus','No source block · Online access off'));
     add(card,'p',x.zahlungsziel_tage+t(' Tage Zahlungsziel',' days to pay'));
     for(const [key,title] of Object.entries(labels)){
       const rows=key==='customers'?[x]:record[key];
       if(!rows.length)continue;
       add(card,'strong',title);
       for(const row of rows)add(card,'pre',Object.entries(row).map(([k,v])=>k+'  '+v).join('\n'));
     }
   }
   const search=field(panel,'cSearch',t('Nummer, Name oder E-Mail suchen','Search number, name or email'));
   const list=add(panel,'div','');
   search.oninput=()=>{
     list.replaceChildren();
     for(const {id,snapshot} of data.list)if([id,...Object.values(snapshot.customers)].join(' ').toLowerCase().includes(search.value.trim().toLowerCase()))show(list,snapshot,id);
   };search.oninput();
   if(data.history.length){
     const h=add(panel,'details','');add(h,'summary',t('Übernahmen · letzte 50','Imports · latest 50'));
     for(const x of data.history)add(h,'p',x.source+' · '+report(x.summary)+' · SHA-256 '+x.digest);
   }
   const area=add(panel,'article','');
   add(area,'h2',t('CSV-Probelauf · v1','CSV dry run · v1'));
   add(area,'p',t('Kunden sind erforderlich. Weitere Dateien müssen sich auf dieselben Kundennummern beziehen. UTF-8 · Semikolon · bis 48 KiB je Paket.','Customers are required. Additional files must use matching customer numbers. UTF-8 · semicolon · up to 48 KiB per package.'));
   const source=field(area,'cSource',t('Quelle · a–z, 0–9, -','Source · a–z, 0–9, -'));source.value='shoplab';
   const slots={},preview=document.createElement('div');preview.id='cReview';
   const reset=()=>preview.replaceChildren();
   const warn=msg=>{reset();el('status').textContent=msg;add(preview,'p',msg).setAttribute('role','alert');};
   area.oninput=e=>{if(!preview.contains(e.target))reset();};
   for(const [key,title] of Object.entries(labels)){
     const section=add(area,'section','');
     add(section,'h3',title+(key==='customers'?' *':''));
     const sample=data.profiles[key].replace(/^\uFEFF/,'').replace(/\r\n?/g,'\n');
     const header=sample.split('\n')[0],keys=header.split(';');
     for(const [suffix,caption,content] of [['',t('Muster','Sample'),sample],['-header',t('Nur Kopfzeile','Header only'),header+'\n']]){
       const link=add(section,'a',caption);link.href='data:text/csv;charset=utf-8,'+encodeURIComponent(content);
       link.download=names[key]+'-v1'+suffix+'.csv';add(section,'span','  ');
     }
     const file=field(section,'cFile'+key,'CSV');file.type='file';file.accept='.csv';
     const mapping=add(section,'details','');
     const prepare=csv=>{
       mapping.replaceChildren();delete slots[key];reset();
       if(!csv)return;
       const [columns,...rows]=readRows(csv);
       if(columns.length!==keys.length||columns.some(x=>!x))throw {status:400};
       add(mapping,'summary',t('Spalten zuordnen','Map columns')+' · '+rows.length);
       const gridBox=grid(mapping);
       const saved=data.history.find(x=>x.source===source.value&&x.mapping[key])?.mapping[key];
       const choices=keys.map((label,i)=>{
         const item=field(gridBox,'cMap'+key+i,label,{'':'—',...columns});
         const index=columns.indexOf(columns.includes(label)?label:saved?.[i]);
         item.value=index<0?'':String(index);if(index<0)mapping.open=true;
         return item;
       });
       slots[key]=()=>{
         const fields=choices.map(x=>columns[x.value]);
         if(fields.includes(undefined)||new Set(fields).size!==fields.length){mapping.open=true;throw {status:400};}
         return {csv,fields};
       };
     };
     section.prepareSample=()=>{file.value='';prepare(sample.trimEnd()+'\n');};
     file.onchange=()=>run(async()=>{
       prepare('');
       const f=file.files[0];if(!f)return;
       try{
         if(f.size>49152)throw Error();
         const csv=new TextDecoder('utf-8',{fatal:true}).decode(await f.arrayBuffer());
         prepare(csv.replace(/\r\n?/g,'\n').replace(/\n+$/,'')+'\n');
         el('status').textContent=title+' · OK';
       }catch{warn(title+t(' · Dateigröße, UTF-8 und Spalten prüfen.',' · Check file size, UTF-8 and columns.'));}
     });
   }
   action(area,'cSample',t('Alle vier Muster laden','Load all four samples'),async()=>{
     for(const section of area.querySelectorAll('section'))section.prepareSample();
     el('status').textContent=t('Muster geladen','Samples loaded');
   });
   action(area,'cPreview',t('Probelauf ohne Speichern','Preview without saving'),async()=>{
     reset();
     if(!slots.customers)return warn(t('Bitte Kunden-CSV auswählen.','Select the customer CSV.'));
     const body={source:source.value.trim(),version:1,files:{}};
     try{for(const [key,get] of Object.entries(slots))body.files[key]=get();}
     catch{return warn(t('Alle Spalten genau einmal zuordnen.','Map every column exactly once.'));}
     if(new TextEncoder().encode(JSON.stringify(body)).length>49152)return warn(t('Paket zu groß.','Package too large.'));
     const snapshot=JSON.stringify(body);
     const result=await api('customers/preview',body);
     if(!area.isConnected)return;
     if(result.error){
       const {profile,row,field}=result.error;
       return warn([labels[profile],row?t('Zeile ','Row ')+row:'',field==='duplicate'?t('Mögliche Dublette. Kundennummer, E-Mail, UID und Anschrift prüfen.','Possible duplicate. Check number, email, VAT ID and address.'):field].filter(Boolean).join(' · '));
     }
     el('status').textContent=result.repeated?t('Bereits übernommen','Already imported'):t('Probelauf · keine Änderung','Preview · no changes');
     add(preview,'h3',el('status').textContent);
     add(preview,'p',report(result.summary));add(preview,'p','SHA-256 '+result.digest);
     if(result.repeated)return;
     for(const row of Object.values(result.rows))show(preview,row,row.reference||t('Neu','New'));
     if(canPublish){
       const confirm=field(preview,'cMatch',t('Quelle, Zuordnungen, Anzahl und Salden geprüft','Source, mappings, counts and balances verified'));confirm.type='checkbox';
       action(preview,'cApply',t('Mit Passkey in den Testbestand übernehmen','Import test records with passkey'),async()=>{
         if(!confirm.checked){confirm.focus();el('status').textContent=t('Abgleich bestätigen.','Confirm reconciliation.');return;}
         const current={source:source.value.trim(),version:1,files:Object.fromEntries(Object.entries(slots).map(([k,get])=>[k,get()]))};
         if(JSON.stringify(current)!==snapshot)return warn(t('Probelauf wiederholen.','Repeat preview.'));
         const applied=await approve({...body,proof:result.proof},'customers/apply');
         if(!applied.verified&&!applied.repeated)return warn(t('Erneut prüfen.','Review again.'));
         await customerPage((applied.repeated?t('Bereits übernommen','Already imported'):t('Testbestand abgeglichen','Test import reconciled'))+' · '+report(applied.summary));
       });
     }
   });
   area.append(preview);
 }
 function readRows(text){
   const rows=[],row=[];let value='',quoted=false,closed=false;
   for(let i=0;i<text.length;i++){
     const ch=text[i];
     if(quoted){
       if(ch!=='"')value+=ch;
       else if(text[i+1]==='"'){value+='"';i++;}
       else{quoted=false;closed=true;}
     }else if(ch===';'||ch==='\n'){
       row.push(value.trim());value='';closed=false;
       if(ch==='\n'&&row.length)rows.push(row.splice(0));
     }else if(ch==='"'&&!value&&!closed)quoted=true;
     else if(closed||ch==='"')throw {status:400};
     else value+=ch;
   }
   if(quoted||rows.length<2||rows.length>501||rows[0].length>64||new Set(rows[0]).size!==rows[0].length||rows.some(r=>r.length!==rows[0].length))throw {status:400};
   return rows;
 }
 function importProducts(data){
   const details=add(panel,'details','');
   add(details,'summary',t('CSV · Spalten zuordnen','CSV · Map columns'));
   const keys=Object.keys(productLabels);
   const download=add(details,'a',t('CSV-Muster herunterladen','Download sample CSV'));
   download.download='products.csv';
   download.href='data:text/csv;charset=utf-8,'+encodeURIComponent(keys.join(';')+'\r\nA-123456;USB;'+data.makers[0].code+';'+data.groups[0].code+';USB123;;;USB;2 m;blue;'+data.suppliers[0].code+';10,00;3\r\n');
   const file=field(details,'pCsv','UTF-8 · ; · ≤ 500');file.type='file';file.accept='.csv';
   const form=add(details,'div','');
   file.onchange=()=>run(async()=>{
     form.replaceChildren();
     const src=file.files[0];if(!src||src.size>1000000)throw {status:400};
     const [headers,...rows]=readRows(new TextDecoder('utf-8',{fatal:true}).decode(await src.arrayBuffer()).replace(/\r\n?/g,'\n').trimEnd()+'\n');
     const box=grid(form);
     const fields=keys.map(key=>{
       const choice=field(box,'map'+key,productLabels[key],{'-1':'—',...headers});
       choice.value=String(headers.indexOf(key));return choice;
     });
     const line=field(form,'pRow',t('Zeile prüfen','Review row'),rows.map((r,i)=>(i+2)+' · '+r.slice(0,2).join(' · ')));
     action(form,'pImport',t('Zeile als neuen Entwurf prüfen','Review row as new draft'),async()=>{
       const seed={};
       fields.forEach((f,i)=>{if(f.value!=='-1')seed[keys[i]]=rows[line.value][f.value];});
       for(const key of ['maker','supplier','group']){const row=data[key+'s'].find(x=>x.code===seed[key])||data[key+'s'].find(x=>x.id===seed[key]);if(!row)throw {status:400};seed[key]=row.id;}
       seed.cost=decimal(seed.cost||'',4);
       await editProduct(data,null,false,seed);
     });
     el('status').textContent=rows.length+' '+t('Zeilen','rows');
   });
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
 async function approve(body,path='templates/release'){
   const {challenge_id,publicKey}=await api('templates/authorize',{art:'aktion',pfad:'/v1/'+path,koerper:body});
   const {response,rawId}=await navigator.credentials.get({publicKey:PublicKeyCredential.parseRequestOptionsFromJSON(publicKey)});
   const {bestaetigung_id}=await api('templates/confirm',{challenge_id,credential_id:enc(rawId),
     client_data_json:enc(response.clientDataJSON),authenticator_data:enc(response.authenticatorData),signatur:enc(response.signature)});
   return api(path,body,bestaetigung_id);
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
 el('catalog').onclick=()=>run(async()=>{
   rememberView('catalog');el('jobs').hidden=true;el('users').hidden=true;el('products').hidden=false;
   await list();
 });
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
        (p.zuletzt_benutzt?t('zuletzt ','last used ')+new Date(p.zuletzt_benutzt).toLocaleString(locale):t('noch nie verwendet','never used'));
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
   if(!data.artikel.length)add(items,'p',t('Noch keine Artikel. Hersteller, Warengruppen und Lieferanten findest Du in der Artikelpflege.','No products yet. Find manufacturers, groups and suppliers in the product editor.'));
   for(const a of data.artikel){
     const row=document.createElement('p');
     const price=a.brutto_cent===null?t('Preis offen','Price pending'):(Number(a.brutto_cent)/100).toLocaleString(locale,{style:'currency',currency:'EUR'});
     row.textContent=a.nummer+' · '+a.name+' · '+({entwurf:t('Entwurf','draft'),aktiv:t('aktiv','active'),gesperrt:t('gesperrt','locked')}[a.status]||a.status)+' · '+price+t(' · Bestand ',' · Stock ')+(a.bestand??t('unbekannt','unknown'))+t(' · Bilder ',' · Images ')+a.bilder;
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
   clearPreview();el('draft').reset();el('items').replaceChildren();el('remember').checked=false;el('session').hidden=true;el('access').hidden=false;}
   el('status').textContent=t('Abgemeldet.','Signed out.');
 });
 run(async()=>{
   try{await resume();}catch(e){
     if(e.status!==401)throw e;
     el('status').textContent='';
   }
 });
})();
