// Co-author: OpenAI Codex
'use strict';
const byId = id => document.getElementById(id);
const dialog = document.querySelector('dialog');
const products = [
 ['Notebook L14','Computer','14″ · 16 GB RAM · 512 GB SSD',89900,'<rect x="61" y="24" width="158" height="102" rx="8"/><path fill="url(#g0)" d="M68 31h144v88H68z"/><path fill="#667d89" d="M61 126h158l23 13H38z"/><rect x="38" y="139" width="204" height="5" rx="2"/>'],
 ['Monitor Q27','Bildschirme','27″ · QHD · USB-C',29990,'<path d="M131 95h18v37h33v6H98v-6h33z"/><rect x="40" y="10" width="200" height="110" rx="6"/><path fill="url(#g1)" d="M46 16h188v97H46z"/>'],
 ['Mini-PC M8','Computer','32 GB RAM · 1 TB SSD · 2,5 Gbit LAN',64900,'<path fill="#577183" d="M51 79l57-44h121l-40 44z"/><path fill="#142839" d="M189 79l40-44v55l-40 42z"/><rect x="51" y="79" width="138" height="53" rx="5"/><circle fill="#75e3c9" cx="73" cy="106" r="6"/><path stroke="#92b3c5" stroke-width="6" d="M110 106h22m8 0h22"/>'],
 ['Dock D12','Zubehör','USB-C · 2 × HDMI · LAN',12990,'<path fill="none" stroke="#304758" stroke-width="7" d="M170 76q75-68 25-53t-95 20"/><rect x="70" y="37" width="38" height="13" rx="4"/><rect x="38" y="74" width="204" height="48" rx="12"/><path stroke="#a2c6d6" stroke-width="10" d="M61 98h29m10 0h29m12 0h19"/><circle fill="#75e3c9" cx="217" cy="98" r="5"/>'],
 ['SSD S2','Speicher','2 TB · USB 3.2',15990,'<g transform="rotate(-18 140 80)"><rect x="66" y="36" width="148" height="96" rx="14"/><rect fill="#486479" x="66" y="30" width="148" height="92" rx="14"/><rect fill="#75e3c9" x="83" y="48" width="36" height="5"/><text x="146" y="101" fill="white">2 TB</text></g>'],
 ['Tastatur K1','Zubehör','DE-Layout · USB',4990,'<rect x="22" y="43" width="236" height="89" rx="10"/>'+Array.from({length:48},(_,i)=>'<rect fill="#96adba" width="15" height="12" rx="2" x="'+(33+i%12*18)+'" y="'+(52+Math.floor(i/12)*16)+'"/>').join('')+'<rect fill="#75e3c9" x="93" y="116" width="94" height="8" rx="2"/>']
];
const count = products.map(()=>0);
const eur = cents => (cents/100).toLocaleString(L.code==='de'?'de-AT':L.code,{style:'currency',currency:'EUR'});
// Texts come from sprachen.js, generated from sprachen/shop/*.json. They contain no HTML.
const language=byId('language');
const raw=products.map(row=>row.slice());
for(const [id,{name}] of Object.entries(SPRACHEN))language.add(new Option(name,id));
// Order: ?lang= in the address, browser languages, German. Nothing is stored on the device.
const wanted=[new URLSearchParams(location.search).get('lang'),...navigator.languages].map(tag=>(tag||'').toLowerCase().split('-')[0]).map(tag=>({no:'nb',nn:'nb',cnr:'sr',sh:'sr'})[tag]||tag);
language.value=wanted.find(id=>Object.hasOwn(SPRACHEN,id))||'de';
let L;
let dark=matchMedia('(prefers-color-scheme: dark)').matches;
function theme(){
 document.documentElement.classList.toggle('dark',dark);
 byId('mode').textContent=dark?L.light:L.dark;
}
byId('mode').onclick=()=>{dark=!dark;theme();};
function localize(){
 L={code:language.value,...SPRACHEN[language.value]};
 document.documentElement.lang=L.code;
 document.title='PPC Shoplab · '+L.title;
 document.querySelector('h1').textContent=L.title;
 document.querySelector('main>p').textContent=L.testNotice;
 document.querySelector('main>small').textContent='PPC · 01';
 document.querySelector('footer span').textContent=L.vat+' 20 %';
 byId('query').placeholder=L.search;
 for(const [id,key] of Object.entries({language:'language',query:'search',group:'allCategories',sort:'recommended',grid:'products',close:'close'}))byId(id).setAttribute('aria-label',L[key]);
 const sort=byId('sort');
 [L.recommended,L.price+' ↑',L.price+' ↓'].forEach((label,i)=>sort.options[i].text=label);
 const group=byId('group'),selected=group.selectedIndex;
 group.replaceChildren(new Option(L.allCategories,''));
 for(const label of [L.computers,L.displays,L.accessories,L.storage])group.add(new Option(label,label));
 for(const label of new Set(products.slice(6).flatMap(row=>row[6]||[row[1]])))group.add(new Option(label,label));
 group.selectedIndex=Math.max(0,selected);
 products.slice(0,6).forEach((row,i)=>{
  row[0]=i===5?L.keyboard+' K1':raw[i][0];
  if(i===5)row[2]=L.germanLayout+' · USB';
  row[1]=L[['computers','displays','computers','accessories','storage','accessories'][i]];
 });
 const facets=byId('facets'),old=facets.value;
 const values=new Set(products.slice(6).flatMap(row=>row[7]||[]));
 facets.hidden=!values.size;facets.replaceChildren(new Option(L.allCategories,''));
 for(const label of [...values].sort())facets.add(new Option(label,label));
 facets.value=values.has(old)?old:'';
 facets.onchange=render;
 theme();update();render();
}
language.onchange=()=>{
 const url=new URL(location.href);
 url.searchParams.set('lang',language.value);
 history.replaceState(null,'',url);
 localize();
};
let shopAccount=null,checkoutControls=()=>{};
const personal=i=>shopAccount?.prices[products[i][8]];
const unit=i=>shopAccount?Number(personal(i)?.gross||0):products[i][3];
function render(){
 const q=byId('query').value.trim().toLowerCase(), category=byId('group').value;
 const ids=products.map((_,i)=>i).filter(i=>(!shopAccount||personal(i))&&(!category||products[i][1]===category||products[i][6]?.includes(category))&&(!byId("facets").value||products[i][7]?.includes(byId("facets").value))&&products[i].slice(0,3).join(' ').toLowerCase().includes(q));
 ids.sort((a,b)=>Number(byId('sort').value)*(unit(a)-unit(b)));
 byId('notice').textContent=ids.length?L.products+': '+ids.length:L.noResults;
 byId('grid').innerHTML=ids.map(i=>{
 const [name,group,desc,price,shape,photo]=products[i];
 if(i>=6)return '<article>'+(photo?'<img alt="" width="220" height="165" src="data:image/jpeg;base64,'+photo+'">':'')+'<small>'+escapeText(group)+'</small><h2>'+escapeText(name)+'</h2><p>'+escapeText(desc)+'</p><div class="row"><strong>'+eur(unit(i))+'</strong><button class="primary" data-add="'+i+'">'+L.addToCart+'</button></div><button data-sheet="'+i+'">PDF</button></article>';
 return `<article><svg aria-hidden="true" viewBox="0 0 280 165" fill="#243f52"><defs><linearGradient id="g${i}" x2="1" y2="1"><stop stop-color="#0e526b"/><stop offset=".54" stop-color="#37aeaa"/><stop offset="1" stop-color="#abe9cd"/></linearGradient></defs><ellipse cx="140" cy="144" rx="100" ry="6" opacity=".12"/>${shape}</svg><small>${group}</small><h2>${escapeText(name)}</h2><p>${desc}</p><div class="row"><strong>${eur(price)}</strong><button class="primary" data-add="${i}">${L.addToCart}</button></div></article>`;
 }).join('');
}
function update(){byId('cart').textContent=L.cart+' ('+count.reduce((a,b)=>a+b,0)+')';}
function basket(review=false){
 const total=count.reduce((v,n,i)=>v+n*unit(i),0);
 byId('title').textContent=review?L.reviewInvoice:L.cart;
 byId('body').innerHTML=!total?'<p>'+L.empty+'</p>':products.map(([name,,,price],i)=>!count[i]?'':`<div class="row item"><span>${escapeText(name)}</span><div class="qty">${review?'':`<button data-minus="${i}" aria-label="− ${escapeText(name)}">−</button>`}${count[i]}${review?'':`<button data-plus="${i}" aria-label="+ ${escapeText(name)}" ${count[i]>=99?'disabled':''}>+</button>`}</div><b>${eur(unit(i)*count[i])}</b></div>`).join('')+`<div class="row item"><b>${L.totalGross}</b><b>${eur(total)}</b></div><p>${L.vat} (20 %) ${eur(shopAccount?total-count.reduce((v,n,i)=>v+n*Number(personal(i)?.net||0),0):Math.round(total/6))}<br>${L.invoiceTerms}</p>`+(review?'<p>'+L.testNotice+'</p><div class="row"><button id="back">'+L.back+'</button><button class="primary" id="finish">'+L.finishTest+'</button></div>':'<button class="primary" id="review">'+L.reviewInvoice+'</button>');
 if(shopAccount)checkoutControls();
 if(!dialog.open) dialog.showModal();
}
for(const id of ['query','group','sort'])byId(id).oninput=render;
byId('cart').onclick=()=>basket();
byId('close').onclick=()=>dialog.close();
byId('grid').onclick=e=>{
 const sheet=e.target.dataset.sheet;
 if(sheet!==undefined){
 const article=e.target.closest('article');
 article.classList.add('printing');
 try{window.print();}finally{article.classList.remove('printing');}
 return;
 }
 const i=e.target.dataset.add;
 if(i===undefined)return;
 if(count[i]>=99){byId('notice').textContent=L.products+': ≤ 99';return;}
 count[i]++;update();byId('notice').textContent=products[i][0]+' · '+L.cart+': '+count[i];
};
byId('body').onclick=e=>{
 const {id,dataset:d}=e.target;
 if(shopAccount&&(id==='finish'||id==='review'))return;
 if(id==='finish'){
 count.fill(0);update();byId('title').textContent=L.testFinished;
 byId('body').innerHTML='<p>'+L.cart+' · '+L.empty+'</p>';
 byId('notice').textContent=L.testFinished;return;
 }
 if(id==='review'||id==='back')return basket(id==='review');
 if(d.minus!==undefined)count[d.minus]--;else if(d.plus!==undefined)count[d.plus]++;else return;
 update();basket();
};
localize();

function escapeText(value){
 return value.replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;').replaceAll("'",'&#39;');
}
async function published(){
 const response=await fetch('./catalog.json',{cache:'no-store',credentials:'omit'});
 if(!response.ok)return;
 const items=await response.json();
 if(!items.length)return;
 for(const item of items){
 const {number,name,group,maker,description,specs,variant,gross,image}=item;
 const photo=typeof image==='string'&&/^[a-zA-Z0-9_-]+$/.test(image)?image.replaceAll('-','+').replaceAll('_','/'):'';
 const attrs=Object.entries(item.features||{}).map(([k,v])=>k+' = '+v);
 products.push([[maker,name,variant].filter(Boolean).join(' · '),group,[number,description,specs,...attrs].filter(Boolean).join(' · '),gross,'',photo,item.groups,attrs,number]);
 count.push(0);
 }
 const sku=new URLSearchParams(location.search).get('sku');
 if(sku&&!byId('query').value)byId('query').value=sku;
 localize();
}
published().catch(()=>{byId('notice').textContent='⚠ '+L.catalogError;});
