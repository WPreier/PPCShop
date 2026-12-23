// Co-author: OpenAI Codex. ShopLab personal test access.
(()=>{
 const panel=byId('account');
 const code=byId('personalCode');
 const note=byId('accessNote');
 let error=false;
 function translate(){
  byId('accountLabel').textContent=L.account;
  byId('accessLogin').textContent=L.signIn;
  byId('accessCreate').textContent=L.createPasskey;
  byId('accessOut').textContent=L.signOut;
  byId('codeLabel').textContent=L.invitationCode;
  note.textContent=error?L.accessFailed:'';
 }
 language.addEventListener('change',translate);
 translate();
 const enc=b=>btoa(String.fromCharCode(...new Uint8Array(b))).replaceAll('+','-').replaceAll('/','_').replaceAll('=','');
 const dec=s=>Uint8Array.from(atob(s.replaceAll('-','+').replaceAll('_','/')),x=>x.charCodeAt(0));
 async function api(path,body={}){
  const res=await fetch('/account/'+path,{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(body),cache:'no-store',redirect:'error'});
  if(!res.ok)throw Error();
  return res.json();
 }
 const address=a=>[a.street,a.zip,a.city,a.country].join(' · ');
 function element(root,tag,text,id){
  const node=document.createElement(tag);node.textContent=text;
  if(id)node.id=id;
  root.append(node);return node;
 }
 function summary(root,doc){
  if(doc.number){
   element(root,'h3',L.orderConfirmation+' · '+doc.number);
   element(root,'small',new Date(doc.date).toLocaleString(L.code)+' · '+doc.customer);
  }
  element(root,'p',doc.name);
  for(const [label,a] of [[L.billingAddress,doc.billing],[L.deliveryAddress,doc.shipping]])element(root,'p',label+' · '+address(a));
  for(const line of doc.lines){
   const item=element(root,'div','');item.className='row item';
   element(item,'span',line.sku+' · '+line.name+' · '+line.qty+' × '+eur(line.gross));
   element(item,'b',eur(line.gross*line.qty));
  }
  element(root,'p',L.net+' '+eur(doc.net)+' · '+L.vat+' '+eur(doc.tax));
  element(root,'strong',L.totalGross+' '+eur(doc.gross));
  if(!doc.number){
   element(root,'p',L.invoiceTerms+' · '+L.paymentDays+' '+doc.terms);
   if(doc.early)element(root,'p',L.earlyDiscount+' '+doc.early/100+' % · '+L.paymentDays+' '+doc.days);
  }
 }
 function showHistory(){
  const root=byId('orderHistory');root.replaceChildren();
  if(!shopAccount)return;
  element(root,'p',L.availableCredit+' · '+eur(shopAccount.available),'credit');
  element(root,'h3',L.myTestOrders+' ('+shopAccount.history.length+')');
  for(const doc of shopAccount.history){
   const details=element(root,'details','');
   element(details,'summary',doc.number+' · '+new Date(doc.date).toLocaleDateString(L.code)+' · '+eur(doc.gross));
   summary(details,doc);
  }
 }
 language.addEventListener('change',showHistory);
 function applyAccount(value){
  if(shopAccount?.customer!==value?.customer){
    count.fill(0);dialog.close();byId('body').replaceChildren();
  }
  shopAccount=value;showHistory();update();render();
 }
 function choose(root,caption,id,options){
  const label=element(root,'label',caption);
  const select=element(label,'select','',id);
  for(const [index,a] of options)select.add(new Option(address(a),index));
  return select;
 }
 checkoutControls=()=>{
  const root=byId('body'),review=byId('review');
  if(!review)return;
  const picks=document.createElement('div');picks.className='delivery';review.before(picks);
  const entries=Object.entries(shopAccount.addresses);
  const billing=choose(picks,L.billingAddress,'billing',entries.filter(([,a])=>a.kind==='billing'));
  const shipping=choose(picks,L.deliveryAddress,'shipping',[]);
  billing.onchange=()=>{
   shipping.replaceChildren();
   for(const [i,a] of entries)if(i===billing.value||a.kind==='shipping')shipping.add(new Option(address(a),i));
  };
  billing.onchange();
  element(picks,'p',L.availableCredit+' · '+eur(shopAccount.available));
  const alert=element(picks,'p','','orderError');alert.setAttribute('role','alert');
  const message=key=>L[({credit:'creditExceeded',address:'austriaOnly'})[key]||'stockChanged'];
  review.onclick=async e=>{
   e.stopPropagation();
   const payload={items:count.flatMap((qty,i)=>qty?[{qty,sku:products[i][8]}]:[]),billing:billing.value,shipping:shipping.value,customer:shopAccount.customer};
   review.disabled=billing.disabled=shipping.disabled=true;
   try{
    const {quote,proof,error}=await api('quote',payload);
    if(!review.isConnected||!dialog.open)return;
    if(error){alert.textContent=message(error);return;}
    root.replaceChildren();
    byId('title').textContent=L.reviewInvoice;
    summary(root,quote);
    element(root,'p',L.testNotice);
    const problem=element(root,'p','','orderError');problem.setAttribute('role','alert');
    const back=element(root,'button',L.back,'back');
    const place=element(root,'button',L.testOrder,'placeOrder');place.className='primary';
    const request=crypto.randomUUID();
    place.onclick=async()=>{
     place.disabled=back.disabled=byId('close').disabled=true;
     dialog.oncancel=e=>e.preventDefault();
     try{
      const answer=await api('place',{...payload,proof,request});
      if(answer.error){problem.textContent=message(answer.error);return;}
      count.fill(0);update();root.replaceChildren();
      byId('title').textContent=L.orderConfirmation;
      element(root,'p',L.testNotice);summary(root,answer.receipt);
      try{applyAccount(await api('account'));}catch{byId('accessNote').textContent=L.accessFailed;}
     }catch{
      problem.textContent=L.accessFailed;place.disabled=false;
     }finally{back.disabled=byId('close').disabled=false;dialog.oncancel=null;}
    };
   }catch{alert.textContent=L.accessFailed;}
   finally{review.disabled=billing.disabled=shipping.disabled=false;}
  };
 };
 async function refresh(){
  const {person}=await api('me');
  applyAccount(person?await api('account'):null);
  byId('accessGuest').hidden=!!person;
  byId('accessOut').hidden=!person;
  byId('person').textContent=person?person.customer+' · '+person.name:'';
 }
 async function login(){
  const {challenge}=await api('login/start');
  const {response:r,rawId}=await navigator.credentials.get({publicKey:{challenge:dec(challenge),userVerification:'required',timeout:90000}});
  await api('login/finish',{challenge,id:enc(rawId),handle:enc(r.userHandle),client:enc(r.clientDataJSON),auth:enc(r.authenticatorData),signature:enc(r.signature)});
  await refresh();
 }
 async function create(){
  const {challenge,handle}=await api('register/start',{code:code.value.trim()});
  code.value='';
  const name='PPC ShopLab '+handle.slice(0,8);
  const {response:r}=await navigator.credentials.create({publicKey:{challenge:dec(challenge),rp:{name:'PPC ShopLab'},user:{id:dec(handle),name,displayName:name},pubKeyCredParams:[{type:'public-key',alg:-7}],authenticatorSelection:{residentKey:'required',requireResidentKey:true,userVerification:'required'},timeout:90000}});
  await api('register/finish',{challenge,client:enc(r.clientDataJSON),attestation:enc(r.attestationObject)});
  await login();
 }
 let busy=false;
 async function run(task){
  if(busy)return;
  busy=true;error=false;translate();
  const buttons=panel.querySelectorAll('button');
  buttons.forEach(b=>b.disabled=true);
  try{await task();}catch{error=true;translate();}
  finally{busy=false;buttons.forEach(b=>b.disabled=false);}
 }
 byId('accessCreate').onclick=()=>run(create);
 byId('accessLogin').onclick=()=>run(login);
 byId('accessOut').onclick=()=>run(async()=>{await api('logout');await refresh();});
 panel.ontoggle=()=>{
  if(panel.open)run(refresh);
  else{code.value='';byId('person').textContent='';}
 };
 if(location.hash==='#account')panel.open=true;
 else if(location.protocol==='https:')run(refresh);
})();
