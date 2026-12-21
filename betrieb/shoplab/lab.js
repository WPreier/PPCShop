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
const eur = cents => (cents/100).toLocaleString(L[0]==='de'?'de-AT':L[0],{style:'currency',currency:'EUR'});
// Co-author: OpenAI Codex. Dictionarys are local and contain no HTML.
const words=`de|Deutsch|Technik für den Arbeitsplatz|Testshop · Keine echte Bestellung oder Zahlung|Suche|Alle Kategorien|Empfohlen|Preis|Computer|Bildschirme|Zubehör|Speicher|Tastatur|Artikel|Keine Treffer|In den Warenkorb|Warenkorb|Leer|Gesamt brutto|USt.|Auf Rechnung · Versand kostenlos|Rechnung prüfen|Zurück|Test abschließen|Test abgeschlossen · Keine Bestellung gesendet|Hell|Dunkel|Schließen
en|English|Workplace technology|Test shop · No real order or payment|Search|All categories|Recommended|Price|Computers|Displays|Accessories|Storage|Keyboard|Products|No results|Add to cart|Cart|Empty|Total incl. tax|VAT|Invoice · Free delivery|Review invoice|Back|Finish test|Test completed · No order sent|Light|Dark|Close
fr|Français|Équipement de bureau|Boutique de test · Aucune commande ni paiement réel|Rechercher|Toutes les catégories|Recommandés|Prix|Ordinateurs|Écrans|Accessoires|Stockage|Clavier|Articles|Aucun résultat|Ajouter au panier|Panier|Vide|Total TTC|TVA|Sur facture · Livraison gratuite|Vérifier la facture|Retour|Terminer le test|Test terminé · Aucune commande envoyée|Clair|Sombre|Fermer
it|Italiano|Tecnologia per l’ufficio|Negozio di prova · Nessun ordine o pagamento reale|Cerca|Tutte le categorie|Consigliati|Prezzo|Computer|Schermi|Accessori|Archiviazione|Tastiera|Articoli|Nessun risultato|Aggiungi al carrello|Carrello|Vuoto|Totale IVA inclusa|IVA|Pagamento su fattura · Spedizione gratuita|Controlla fattura|Indietro|Termina prova|Prova conclusa · Nessun ordine inviato|Chiaro|Scuro|Chiudi
es|Español|Tecnología para la oficina|Tienda de prueba · Sin pedidos ni pagos reales|Buscar|Todas las categorías|Recomendados|Precio|Ordenadores|Pantallas|Accesorios|Almacenamiento|Teclado|Artículos|Sin resultados|Añadir a la cesta|Cesta|Vacía|Total con IVA|IVA|Pago por factura · Envío gratuito|Revisar factura|Volver|Finalizar prueba|Prueba finalizada · No se ha enviado ningún pedido|Claro|Oscuro|Cerrar
pt|Português|Tecnologia para o escritório|Loja de teste · Sem encomendas nem pagamentos reais|Pesquisar|Todas as categorias|Recomendados|Preço|Computadores|Ecrãs|Acessórios|Armazenamento|Teclado|Artigos|Sem resultados|Adicionar ao carrinho|Carrinho|Vazio|Total com IVA|IVA|Pagamento por fatura · Envio gratuito|Verificar fatura|Voltar|Concluir teste|Teste concluído · Nenhuma encomenda enviada|Claro|Escuro|Fechar
nl|Nederlands|Technologie voor de werkplek|Testwinkel · Geen echte bestelling of betaling|Zoeken|Alle categorieën|Aanbevolen|Prijs|Computers|Schermen|Accessoires|Opslag|Toetsenbord|Artikelen|Geen resultaten|In winkelwagen|Winkelwagen|Leeg|Totaal incl. btw|Btw|Op factuur · Gratis verzending|Factuur controleren|Terug|Test afronden|Test voltooid · Geen bestelling verzonden|Licht|Donker|Sluiten
pl|Polski|Technologia do biura|Sklep testowy · Bez rzeczywistych zamówień i płatności|Szukaj|Wszystkie kategorie|Polecane|Cena|Komputery|Monitory|Akcesoria|Pamięć|Klawiatura|Produkty|Brak wyników|Dodaj do koszyka|Koszyk|Pusty|Razem brutto|VAT|Na fakturę · Bezpłatna dostawa|Sprawdź fakturę|Wróć|Zakończ test|Test zakończony · Nie wysłano zamówienia|Jasny|Ciemny|Zamknij
cs|Čeština|Technika do kanceláře|Testovací obchod · Žádná skutečná objednávka ani platba|Hledat|Všechny kategorie|Doporučené|Cena|Počítače|Monitory|Příslušenství|Úložiště|Klávesnice|Produkty|Bez výsledků|Do košíku|Košík|Prázdný|Celkem s DPH|DPH|Na fakturu · Doprava zdarma|Zkontrolovat fakturu|Zpět|Ukončit test|Test dokončen · Objednávka nebyla odeslána|Světlý|Tmavý|Zavřít
sk|Slovenčina|Technika do kancelárie|Testovací obchod · Žiadna skutočná objednávka ani platba|Hľadať|Všetky kategórie|Odporúčané|Cena|Počítače|Monitory|Príslušenstvo|Úložisko|Klávesnica|Produkty|Bez výsledkov|Do košíka|Košík|Prázdny|Spolu s DPH|DPH|Na faktúru · Doprava zadarmo|Skontrolovať faktúru|Späť|Ukončiť test|Test dokončený · Objednávka nebola odoslaná|Svetlý|Tmavý|Zavrieť
sl|Slovenščina|Tehnologija za pisarno|Testna trgovina · Brez pravega naročila ali plačila|Iskanje|Vse kategorije|Priporočeno|Cena|Računalniki|Zasloni|Dodatki|Shramba|Tipkovnica|Izdelki|Ni zadetkov|V košarico|Košarica|Prazna|Skupaj z DDV|DDV|Na račun · Brezplačna dostava|Preveri račun|Nazaj|Zaključi test|Test končan · Naročilo ni poslano|Svetlo|Temno|Zapri
hr|Hrvatski|Tehnologija za ured|Probna trgovina · Bez stvarne narudžbe ili plaćanja|Pretraži|Sve kategorije|Preporučeno|Cijena|Računala|Zasloni|Pribor|Pohrana|Tipkovnica|Proizvodi|Nema rezultata|U košaricu|Košarica|Prazna|Ukupno s PDV-om|PDV|Na račun · Besplatna dostava|Provjeri račun|Natrag|Završi test|Test završen · Narudžba nije poslana|Svijetlo|Tamno|Zatvori
hu|Magyar|Irodai technológia|Tesztáruház · Nincs valódi rendelés vagy fizetés|Keresés|Minden kategória|Ajánlott|Ár|Számítógépek|Kijelzők|Tartozékok|Tárhely|Billentyűzet|Termékek|Nincs találat|Kosárba|Kosár|Üres|Bruttó összeg|ÁFA|Számlára · Ingyenes szállítás|Számla ellenőrzése|Vissza|Teszt befejezése|Teszt kész · Nem küldtünk rendelést|Világos|Sötét|Bezárás
ro|Română|Tehnologie pentru birou|Magazin de test · Fără comenzi sau plăți reale|Caută|Toate categoriile|Recomandate|Preț|Calculatoare|Monitoare|Accesorii|Stocare|Tastatură|Produse|Niciun rezultat|Adaugă în coș|Coș|Gol|Total cu TVA|TVA|Pe factură · Livrare gratuită|Verifică factura|Înapoi|Încheie testul|Test încheiat · Nicio comandă trimisă|Luminos|Întunecat|Închide
sv|Svenska|Teknik för arbetsplatsen|Testbutik · Ingen riktig beställning eller betalning|Sök|Alla kategorier|Rekommenderat|Pris|Datorer|Skärmar|Tillbehör|Lagring|Tangentbord|Produkter|Inga träffar|Lägg i varukorgen|Varukorg|Tom|Totalt inkl. moms|Moms|Faktura · Fri frakt|Granska fakturan|Tillbaka|Avsluta test|Test klart · Ingen beställning skickades|Ljust|Mörkt|Stäng
da|Dansk|Teknologi til arbejdspladsen|Testbutik · Ingen rigtig ordre eller betaling|Søg|Alle kategorier|Anbefalet|Pris|Computere|Skærme|Tilbehør|Lagerplads|Tastatur|Produkter|Ingen resultater|Læg i kurv|Kurv|Tom|I alt inkl. moms|Moms|Faktura · Gratis levering|Gennemgå faktura|Tilbage|Afslut test|Test afsluttet · Ingen ordre sendt|Lys|Mørk|Luk
fi|Suomi|Tekniikkaa työpaikalle|Testikauppa · Ei oikeaa tilausta tai maksua|Haku|Kaikki luokat|Suositellut|Hinta|Tietokoneet|Näytöt|Lisävarusteet|Tallennustila|Näppäimistö|Tuotteet|Ei tuloksia|Lisää koriin|Ostoskori|Tyhjä|Yhteensä sis. ALV|ALV|Lasku · Ilmainen toimitus|Tarkista lasku|Takaisin|Lopeta testi|Testi päättyi · Tilausta ei lähetetty|Vaalea|Tumma|Sulje
et|Eesti|Kontoritehnika|Testpood · Tegelikku tellimust ega makset ei tehta|Otsi|Kõik kategooriad|Soovitatud|Hind|Arvutid|Ekraanid|Tarvikud|Salvestusseadmed|Klaviatuur|Tooted|Tulemusi pole|Lisa ostukorvi|Ostukorv|Tühi|Kokku koos käibemaksuga|Käibemaks|Arvega · Tasuta tarne|Kontrolli arvet|Tagasi|Lõpeta test|Test lõppes · Tellimust ei saadetud|Hele|Tume|Sulge
lv|Latviešu|Biroja tehnika|Testa veikals · Bez īsta pasūtījuma vai maksājuma|Meklēt|Visas kategorijas|Ieteicamie|Cena|Datori|Ekrāni|Piederumi|Datu glabāšana|Tastatūra|Preces|Nav rezultātu|Pievienot grozam|Grozs|Tukšs|Kopā ar PVN|PVN|Ar rēķinu · Bezmaksas piegāde|Pārbaudīt rēķinu|Atpakaļ|Pabeigt testu|Tests pabeigts · Pasūtījums netika nosūtīts|Gaišs|Tumšs|Aizvērt
lt|Lietuvių|Biuro technika|Bandomoji parduotuvė · Be tikrų užsakymų ar mokėjimų|Ieškoti|Visos kategorijos|Rekomenduojama|Kaina|Kompiuteriai|Monitoriai|Priedai|Duomenų saugyklos|Klaviatūra|Prekės|Rezultatų nėra|Į krepšelį|Krepšelis|Tuščias|Iš viso su PVM|PVM|Pagal sąskaitą · Nemokamas pristatymas|Tikrinti sąskaitą|Atgal|Baigti bandymą|Bandymas baigtas · Užsakymas neišsiųstas|Šviesus|Tamsus|Uždaryti
ca|Català|Tecnologia per a l’oficina|Botiga de proves · Sense comandes ni pagaments reals|Cerca|Totes les categories|Recomanats|Preu|Ordinadors|Pantalles|Accessoris|Emmagatzematge|Teclat|Articles|Sense resultats|Afegeix a la cistella|Cistella|Buida|Total amb IVA|IVA|Pagament per factura · Enviament gratuït|Revisa la factura|Enrere|Acaba la prova|Prova acabada · No s’ha enviat cap comanda|Clar|Fosc|Tanca
gl|Galego|Tecnoloxía para a oficina|Tenda de proba · Sen pedidos nin pagamentos reais|Buscar|Todas as categorías|Recomendados|Prezo|Ordenadores|Pantallas|Accesorios|Almacenamento|Teclado|Artigos|Sen resultados|Engadir á cesta|Cesta|Baleira|Total con IVE|IVE|Pagamento por factura · Envío gratuíto|Revisar factura|Volver|Rematar proba|Proba rematada · Non se enviou ningún pedido|Claro|Escuro|Pechar
ga|Gaeilge|Teicneolaíocht don oifig|Siopa tástála · Gan ordú ná íocaíocht iarbhír|Cuardaigh|Gach catagóir|Molta|Praghas|Ríomhairí|Scáileáin|Gabhálais|Stóráil|Méarchlár|Táirgí|Gan torthaí|Cuir sa chiseán|Ciseán|Folamh|Iomlán le CBL|CBL|Ar sonrasc · Seachadadh saor in aisce|Seiceáil an sonrasc|Ar ais|Críochnaigh an tástáil|Tástáil críochnaithe · Níor seoladh ordú|Geal|Dorcha|Dún
tr|Türkçe|Ofis teknolojisi|Test mağazası · Gerçek sipariş veya ödeme yok|Ara|Tüm kategoriler|Önerilen|Fiyat|Bilgisayarlar|Ekranlar|Aksesuarlar|Depolama|Klavye|Ürünler|Sonuç yok|Sepete ekle|Sepet|Boş|KDV dahil toplam|KDV|Faturalı · Ücretsiz kargo|Faturayı incele|Geri|Testi bitir|Test tamamlandı · Sipariş gönderilmedi|Açık|Koyu|Kapat`.split('\n').map(line=>line.split('|'));
const language=byId('language');
const raw=products.map(row=>row.slice());
for(const [id,label] of words)language.add(new Option(label,id));
let L;
let dark=matchMedia('(prefers-color-scheme: dark)').matches;
function theme(){
 document.documentElement.classList.toggle('dark',dark);
 byId('mode').textContent=L[dark?25:26];
}
byId('mode').onclick=()=>{dark=!dark;theme();};
function localize(){
 L=words[language.selectedIndex];
 document.documentElement.lang=L[0];
 document.title='PPC Shoplab · '+L[2];
 document.querySelector('h1').textContent=L[2];
 document.querySelector('main>p').textContent=L[3];
 document.querySelector('main>small').textContent='PPC · 01';
 document.querySelector('footer span').textContent=L[19]+' 20 %';
 byId('query').placeholder=L[4];
 for(const [id,index] of Object.entries({query:4,group:5,sort:6,grid:13,close:27}))byId(id).setAttribute('aria-label',L[index]);
 const sort=byId('sort');
 [L[6],L[7]+' ↑',L[7]+' ↓'].forEach((label,i)=>sort.options[i].text=label);
 const group=byId('group'),selected=group.selectedIndex;
 group.replaceChildren(new Option(L[5],''));
 for(const label of L.slice(8,12))group.add(new Option(label,label));

 for(const label of new Set(products.slice(6).flatMap(row=>row[6]||[row[1]])))group.add(new Option(label,label));
 group.selectedIndex=Math.max(0,selected);
 products.slice(0,6).forEach((row,i)=>{
  row[0]=i===5?L[12]+' K1':raw[i][0];
  row[1]=L[[8,9,8,10,11,10][i]];
 });
 const facets=byId('facets'),old=facets.value;
 const values=new Set(products.slice(6).flatMap(row=>row[7]||[]));
 facets.hidden=!values.size;facets.replaceChildren(new Option(L[5],''));
 for(const label of [...values].sort())facets.add(new Option(label,label));
 facets.value=values.has(old)?old:'';
 facets.onchange=render;
 theme();update();render();
}
language.onchange=localize;
let shopAccount=null,checkoutControls=()=>{};
const personal=i=>shopAccount?.prices[products[i][8]];
const unit=i=>shopAccount?Number(personal(i)?.gross||0):products[i][3];
function render(){
 const q=byId('query').value.trim().toLowerCase(), category=byId('group').value;
 const ids=products.map((_,i)=>i).filter(i=>(!shopAccount||personal(i))&&(!category||products[i][1]===category||products[i][6]?.includes(category))&&(!byId("facets").value||products[i][7]?.includes(byId("facets").value))&&products[i].slice(0,3).join(' ').toLowerCase().includes(q));
 ids.sort((a,b)=>Number(byId('sort').value)*(unit(a)-unit(b)));
 byId('notice').textContent=ids.length?L[13]+': '+ids.length:L[14];
 byId('grid').innerHTML=ids.map(i=>{
 const [name,group,desc,price,shape,photo]=products[i];
 if(i>=6)return '<article>'+(photo?'<img alt="" width="220" height="165" src="data:image/jpeg;base64,'+photo+'">':'')+'<small>'+escapeText(group)+'</small><h2>'+escapeText(name)+'</h2><p>'+escapeText(desc)+'</p><div class="row"><strong>'+eur(unit(i))+'</strong><button class="primary" data-add="'+i+'">'+L[15]+'</button></div><button data-sheet="'+i+'">PDF</button></article>';
 return `<article><svg aria-hidden="true" viewBox="0 0 280 165" fill="#243f52"><defs><linearGradient id="g${i}" x2="1" y2="1"><stop stop-color="#0e526b"/><stop offset=".54" stop-color="#37aeaa"/><stop offset="1" stop-color="#abe9cd"/></linearGradient></defs><ellipse cx="140" cy="144" rx="100" ry="6" opacity=".12"/>${shape}</svg><small>${group}</small><h2>${escapeText(name)}</h2><p>${desc}</p><div class="row"><strong>${eur(price)}</strong><button class="primary" data-add="${i}">${L[15]}</button></div></article>`;
 }).join('');
}
function update(){byId('cart').textContent=L[16]+' ('+count.reduce((a,b)=>a+b,0)+')';}
function basket(review=false){
 const total=count.reduce((v,n,i)=>v+n*unit(i),0);
 byId('title').textContent=review?L[21]:L[16];
 byId('body').innerHTML=!total?'<p>'+L[17]+'</p>':products.map(([name,,,price],i)=>!count[i]?'':`<div class="row item"><span>${escapeText(name)}</span><div class="qty">${review?'':`<button data-minus="${i}" aria-label="− ${escapeText(name)}">−</button>`}${count[i]}${review?'':`<button data-plus="${i}" aria-label="+ ${escapeText(name)}" ${count[i]>=99?'disabled':''}>+</button>`}</div><b>${eur(unit(i)*count[i])}</b></div>`).join('')+`<div class="row item"><b>${L[18]}</b><b>${eur(total)}</b></div><p>${L[19]} (20 %) ${eur(shopAccount?total-count.reduce((v,n,i)=>v+n*Number(personal(i)?.net||0),0):Math.round(total/6))}<br>${L[20]}</p>`+(review?'<p>'+L[3]+'</p><div class="row"><button id="back">'+L[22]+'</button><button class="primary" id="finish">'+L[23]+'</button></div>':'<button class="primary" id="review">'+L[21]+'</button>');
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
 if(count[i]>=99){byId('notice').textContent=L[13]+': ≤ 99';return;}
 count[i]++;update();byId('notice').textContent=products[i][0]+' · '+L[16]+': '+count[i];
};
byId('body').onclick=e=>{
 const {id,dataset:d}=e.target;
 if(shopAccount&&(id==='finish'||id==='review'))return;
 if(id==='finish'){
 count.fill(0);update();byId('title').textContent=L[24];
 byId('body').innerHTML='<p>'+L[16]+' · '+L[17]+'</p>';
 byId('notice').textContent=L[24];return;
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
published().catch(()=>{byId('notice').textContent='⚠ '+L[13];});
