// Co-Autor: OpenAI Codex
'use strict';
const byId = id => document.getElementById(id);
const dialog = document.querySelector('dialog');
const products = [
 ['Notebook L14','Computer','14 Zoll · 16 GB RAM · 512 GB SSD',89900,'<rect x="61" y="24" width="158" height="102" rx="8"/><path fill="url(#g0)" d="M68 31h144v88H68z"/><path fill="#667d89" d="M61 126h158l23 13H38z"/><rect x="38" y="139" width="204" height="5" rx="2"/>'],
 ['Monitor Q27','Bildschirme','27 Zoll · QHD · USB-C',29990,'<path d="M131 95h18v37h33v6H98v-6h33z"/><rect x="40" y="10" width="200" height="110" rx="6"/><path fill="url(#g1)" d="M46 16h188v97H46z"/>'],
 ['Mini-PC M8','Computer','32 GB RAM · 1 TB SSD · 2,5 Gbit LAN',64900,'<path fill="#577183" d="M51 79l57-44h121l-40 44z"/><path fill="#142839" d="M189 79l40-44v55l-40 42z"/><rect x="51" y="79" width="138" height="53" rx="5"/><circle fill="#75e3c9" cx="73" cy="106" r="6"/><path stroke="#92b3c5" stroke-width="6" d="M110 106h22m8 0h22"/>'],
 ['Dock D12','Zubehör','USB-C · 2 × HDMI · LAN',12990,'<path fill="none" stroke="#304758" stroke-width="7" d="M170 76q75-68 25-53t-95 20"/><rect x="70" y="37" width="38" height="13" rx="4"/><rect x="38" y="74" width="204" height="48" rx="12"/><path stroke="#a2c6d6" stroke-width="10" d="M61 98h29m10 0h29m12 0h19"/><circle fill="#75e3c9" cx="217" cy="98" r="5"/>'],
 ['SSD S2','Speicher','2 TB · extern · USB 3.2',15990,'<g transform="rotate(-18 140 80)"><rect x="66" y="36" width="148" height="96" rx="14"/><rect fill="#486479" x="66" y="30" width="148" height="92" rx="14"/><rect fill="#75e3c9" x="83" y="48" width="36" height="5"/><text x="146" y="101" fill="white">2 TB</text></g>'],
 ['Tastatur K1','Zubehör','DE-Layout · kabelgebunden · USB',4990,'<rect x="22" y="43" width="236" height="89" rx="10"/>'+Array.from({length:48},(_,i)=>'<rect fill="#96adba" width="15" height="12" rx="2" x="'+(33+i%12*18)+'" y="'+(52+Math.floor(i/12)*16)+'"/>').join('')+'<rect fill="#75e3c9" x="93" y="116" width="94" height="8" rx="2"/>']
];
const count = products.map(()=>0);
const eur = cents => (cents/100).toLocaleString('de-AT',{style:'currency',currency:'EUR'});
for(const group of new Set(products.map(p=>p[1]))) byId('group').add(new Option(group,group));
function render(){
 const q=byId('query').value.trim().toLowerCase(), category=byId('group').value;
 const ids=products.map((_,i)=>i).filter(i=>(!category||products[i][1]===category)&&products[i].slice(0,3).join(' ').toLowerCase().includes(q));
 ids.sort((a,b)=>Number(byId('sort').value)*(products[a][3]-products[b][3]));
 byId('notice').textContent=ids.length?ids.length+' Artikel':'Keine Treffer. Bitte Suche oder Kategorie ändern.';
 byId('grid').innerHTML=ids.map(i=>{
 const [name,group,desc,price,shape]=products[i];
 return `<article><svg aria-hidden="true" viewBox="0 0 280 165" fill="#243f52"><defs><linearGradient id="g${i}" x2="1" y2="1"><stop stop-color="#0e526b"/><stop offset=".54" stop-color="#37aeaa"/><stop offset="1" stop-color="#abe9cd"/></linearGradient></defs><ellipse cx="140" cy="144" rx="100" ry="6" opacity=".12"/>${shape}</svg><small>${group}</small><h2>${name}</h2><p>${desc}</p><div class="row"><strong>${eur(price)}</strong><button class="primary" data-add="${i}">In den Warenkorb</button></div></article>`;
 }).join('');
}
function update(){byId('cart').textContent='Warenkorb ('+count.reduce((a,b)=>a+b,0)+')';}
function basket(review=false){
 const total=count.reduce((v,n,i)=>v+n*products[i][3],0);
 byId('title').textContent=review?'Rechnungsvorschau':'Warenkorb';
 byId('body').innerHTML=!total?'<p>Dein Warenkorb ist leer.</p>':products.map(([name,,,price],i)=>!count[i]?'':`<div class="row item"><span>${name}</span><div class="qty">${review?'':`<button data-minus="${i}" aria-label="Weniger ${name}">−</button>`}${count[i]}${review?'':`<button data-plus="${i}" aria-label="Mehr ${name}" ${count[i]>=99?'disabled':''}>+</button>`}</div><b>${eur(price*count[i])}</b></div>`).join('')+`<div class="row item"><b>Gesamt brutto</b><b>${eur(total)}</b></div><p>Enthaltene USt. (20 %) ${eur(Math.round(total/6))}<br>Auf Rechnung · Testkunde · Versand 0,00 €</p>`+(review?'<p>Simulation ohne Übermittlung. Es entsteht keine Rechnung.</p><div class="row"><button id="back">Zurück</button><button class="primary" id="finish">Test abschließen</button></div>':'<button class="primary" id="review">Rechnung prüfen</button>');
 if(!dialog.open) dialog.showModal();
}
for(const id of ['query','group','sort'])byId(id).oninput=render;
byId('cart').onclick=()=>basket();
byId('close').onclick=()=>dialog.close();
byId('grid').onclick=e=>{
 const i=e.target.dataset.add;
 if(i===undefined)return;
 if(count[i]>=99){byId('notice').textContent='Maximal 99 Stück je Artikel.';return;}
 count[i]++;update();byId('notice').textContent=products[i][0]+' im Warenkorb · '+count[i]+' Stück';
};
byId('body').onclick=e=>{
 const {id,dataset:d}=e.target;
 if(id==='finish'){
 count.fill(0);update();byId('title').textContent='Test abgeschlossen';
 byId('body').innerHTML='<p>Keine Bestellung gesendet. Der Warenkorb ist wieder leer.</p>';
 byId('notice').textContent='Test abgeschlossen.';return;
 }
 if(id==='review'||id==='back')return basket(id==='review');
 if(d.minus!==undefined)count[d.minus]--;else if(d.plus!==undefined)count[d.plus]++;else return;
 update();basket();
};
render();
