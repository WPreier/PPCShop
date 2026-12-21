// Co-author: OpenAI Codex. ShopLab personal test access.
(()=>{
 const labels=`de|Kundenkonto|Mit Passkey anmelden|Einladungscode|Passkey anlegen|Abmelden|Zugang fehlgeschlagen. Bitte erneut versuchen.
en|My account|Sign in with passkey|Invitation code|Create passkey|Sign out|Access failed. Please try again.
fr|Mon compte|Connexion par clé d’accès|Code d’invitation|Créer une clé d’accès|Déconnexion|Échec de l’accès. Réessayez.
it|Account|Accedi con passkey|Codice di invito|Crea passkey|Esci|Accesso non riuscito. Riprova.
es|Mi cuenta|Entrar con clave de acceso|Código de invitación|Crear clave de acceso|Salir|Error de acceso. Inténtalo de nuevo.
pt|A minha conta|Entrar com chave de acesso|Código de convite|Criar chave de acesso|Sair|Falha de acesso. Tente novamente.
nl|Mijn account|Inloggen met passkey|Uitnodigingscode|Passkey aanmaken|Uitloggen|Toegang mislukt. Probeer opnieuw.
pl|Moje konto|Zaloguj kluczem dostępu|Kod zaproszenia|Utwórz klucz dostępu|Wyloguj|Nie udało się uzyskać dostępu. Spróbuj ponownie.
cs|Můj účet|Přihlásit přístupovým klíčem|Kód pozvánky|Vytvořit přístupový klíč|Odhlásit|Přístup se nezdařil. Zkuste to znovu.
sk|Môj účet|Prihlásiť prístupovým kľúčom|Kód pozvánky|Vytvoriť prístupový kľúč|Odhlásiť|Prístup zlyhal. Skúste znova.
sl|Moj račun|Prijava s ključem za dostop|Koda povabila|Ustvari ključ za dostop|Odjava|Dostop ni uspel. Poskusite znova.
hr|Moj račun|Prijava pristupnim ključem|Kod pozivnice|Izradi pristupni ključ|Odjava|Pristup nije uspio. Pokušajte ponovno.
hu|Fiókom|Belépés hozzáférési kulccsal|Meghívókód|Hozzáférési kulcs létrehozása|Kilépés|Sikertelen hozzáférés. Próbálja újra.
ro|Contul meu|Autentificare cu cheie de acces|Cod de invitație|Creează cheie de acces|Deconectare|Acces nereușit. Încercați din nou.
sv|Mitt konto|Logga in med nyckel|Inbjudningskod|Skapa nyckel|Logga ut|Åtkomst misslyckades. Försök igen.
da|Min konto|Log ind med adgangsnøgle|Invitationskode|Opret adgangsnøgle|Log ud|Adgang mislykkedes. Prøv igen.
fi|Oma tili|Kirjaudu pääsyavaimella|Kutsukoodi|Luo pääsyavain|Kirjaudu ulos|Pääsy epäonnistui. Yritä uudelleen.
et|Minu konto|Sisene pääsuvõtmega|Kutsekood|Loo pääsuvõti|Logi välja|Juurdepääs ebaõnnestus. Proovi uuesti.
lv|Mans konts|Ieiet ar piekļuves atslēgu|Uzaicinājuma kods|Izveidot piekļuves atslēgu|Iziet|Piekļuve neizdevās. Mēģiniet vēlreiz.
lt|Mano paskyra|Prisijungti prieigos raktu|Kvietimo kodas|Sukurti prieigos raktą|Atsijungti|Prieiga nepavyko. Bandykite dar kartą.
ca|El meu compte|Entra amb clau d’accés|Codi d’invitació|Crea una clau d’accés|Surt|Ha fallat l’accés. Torna-ho a provar.
gl|A miña conta|Entrar con chave de acceso|Código de convite|Crear chave de acceso|Saír|Fallou o acceso. Téntao de novo.
ga|Mo chuntas|Logáil isteach le pas-eochair|Cód cuiridh|Cruthaigh pas-eochair|Logáil amach|Theip ar rochtain. Bain triail eile as.
tr|Hesabım|Geçiş anahtarıyla giriş|Davet kodu|Geçiş anahtarı oluştur|Çıkış|Erişim başarısız. Yeniden deneyin.`.split('\n').map(row=>row.split('|'));
 const panel=byId('account');
 const code=byId('personalCode');
 const note=byId('accessNote');
 let error=false;
 function translate(){
  const [,account,login,invite,create,out,failed]=labels.find(row=>row[0]===L[0])||labels[1];
  byId('accountLabel').textContent=account;
  byId('accessLogin').textContent=login;
  byId('accessCreate').textContent=create;
  byId('accessOut').textContent=out;
  byId('codeLabel').textContent=invite;
  note.textContent=error?failed:'';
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
 const lex=`de|Rechnungsadresse|Lieferadresse|Verfügbarer Kredit|Testbestellung auf Rechnung|Auftragsbestätigung|Meine Testbestellungen|Bestand oder Preis geändert|Kreditlimit überschritten|Nur Adressen in Österreich|Zahlungsziel in Tagen|Skonto|Netto
en|Billing address|Delivery address|Available credit|Test order on invoice|Order confirmation|My test orders|Stock or price changed|Credit limit exceeded|Austrian addresses only|Payment term in days|Early payment discount|Net
fr|Facturation|Livraison|Crédit disponible|Commande test sur facture|Confirmation de commande|Mes commandes test|Stock ou prix modifié|Plafond dépassé|Adresses en Autriche uniquement|Délai en jours|Escompte|HT
it|Fatturazione|Consegna|Credito disponibile|Ordine di prova su fattura|Conferma ordine|Ordini di prova|Prezzo o scorte variati|Credito superato|Solo indirizzi austriaci|Termine in giorni|Sconto anticipato|Netto
es|Facturación|Entrega|Crédito disponible|Pedido de prueba con factura|Confirmación del pedido|Pedidos de prueba|Cambio de precio o existencias|Crédito superado|Solo direcciones de Austria|Plazo en días|Pronto pago|Neto
pt|Faturação|Entrega|Crédito disponível|Encomenda de teste com fatura|Confirmação da encomenda|Encomendas de teste|Preço ou stock alterado|Limite excedido|Só moradas austríacas|Prazo em dias|Desconto antecipado|Líquido
nl|Factuuradres|Bezorgadres|Beschikbaar krediet|Testbestelling op rekening|Orderbevestiging|Testbestellingen|Prijs of voorraad gewijzigd|Kredietlimiet overschreden|Alleen Oostenrijkse adressen|Betaaltermijn in dagen|Betalingskorting|Netto
pl|Adres faktury|Adres dostawy|Dostępny kredyt|Zamówienie testowe na fakturę|Potwierdzenie zamówienia|Zamówienia testowe|Zmiana ceny lub stanu|Przekroczony limit|Tylko adresy w Austrii|Termin w dniach|Skonto|Netto
cs|Fakturační adresa|Doručení|Dostupný úvěr|Testovací objednávka na fakturu|Potvrzení objednávky|Testovací objednávky|Změna ceny nebo zásob|Překročen limit|Pouze rakouské adresy|Splatnost ve dnech|Skonto|Bez DPH
sk|Fakturačná adresa|Doručenie|Dostupný úver|Testovacia objednávka na faktúru|Potvrdenie objednávky|Testovacie objednávky|Zmena ceny alebo zásob|Prekročený limit|Len rakúske adresy|Splatnosť v dňoch|Skonto|Bez DPH
sl|Naslov računa|Dostava|Razpoložljiv kredit|Testno naročilo na račun|Potrditev naročila|Testna naročila|Sprememba cene ali zaloge|Kredit presežen|Samo avstrijski naslovi|Rok v dneh|Skonto|Neto
hr|Adresa računa|Dostava|Dostupan kredit|Probna narudžba na račun|Potvrda narudžbe|Probne narudžbe|Promjena cijene ili zaliha|Prekoračen limit|Samo austrijske adrese|Rok u danima|Skonto|Neto
hu|Számlázási cím|Szállítás|Elérhető hitel|Próbarendelés számlára|Visszaigazolás|Próbarendelések|Ár vagy készlet változott|Hitelkeret túllépve|Csak osztrák címek|Határidő napokban|Skontó|Nettó
ro|Facturare|Livrare|Credit disponibil|Comandă de test pe factură|Confirmare comandă|Comenzi de test|Preț sau stoc modificat|Limită depășită|Doar adrese austriece|Termen în zile|Scont|Net
sv|Fakturaadress|Leverans|Tillgänglig kredit|Testorder mot faktura|Orderbekräftelse|Testordrar|Pris eller lager ändrat|Kreditgräns överskriden|Endast österrikiska adresser|Betalningstid i dagar|Kassarabatt|Netto
da|Fakturaadresse|Levering|Tilgængelig kredit|Testordre på faktura|Ordrebekræftelse|Testordrer|Pris eller lager ændret|Kreditgrænse overskredet|Kun østrigske adresser|Frist i dage|Kontantrabat|Netto
fi|Laskutusosoite|Toimitus|Luottoa jäljellä|Testitilaus laskulla|Tilausvahvistus|Testitilaukset|Hinta tai saldo muuttui|Luottoraja ylittyi|Vain Itävallan osoitteet|Maksuaika päivinä|Käteisalennus|Veroton
et|Arve aadress|Tarne|Vaba krediit|Proovitellimus arvega|Tellimuse kinnitus|Proovitellimused|Hind või kogus muutus|Krediidilimiit ületatud|Ainult Austria aadressid|Tähtaeg päevades|Maksetähtaega ennetav soodustus|Neto
lv|Rēķina adrese|Piegāde|Pieejamais kredīts|Testa pasūtījums ar rēķinu|Pasūtījuma apstiprinājums|Testa pasūtījumi|Cena vai krājumi mainīti|Pārsniegts limits|Tikai Austrijas adreses|Termiņš dienās|Skonto|Neto
lt|Sąskaitos adresas|Pristatymas|Galimas kreditas|Bandomasis užsakymas su sąskaita|Užsakymo patvirtinimas|Bandomieji užsakymai|Kaina arba likutis pasikeitė|Viršytas limitas|Tik Austrijos adresai|Terminas dienomis|Skontas|Neto
ca|Facturació|Lliurament|Crèdit disponible|Comanda de prova amb factura|Confirmació de comanda|Comandes de prova|Canvi de preu o estoc|Límit superat|Només adreces d’Àustria|Termini en dies|Pagament anticipat|Net
gl|Facturación|Entrega|Crédito dispoñible|Pedido de proba con factura|Confirmación do pedido|Pedidos de proba|Cambio de prezo ou stock|Límite superado|Só enderezos de Austria|Prazo en días|Desconto por pronto pago|Neto
ga|Seoladh billeála|Seachadadh|Creidmheas ar fáil|Ordú tástála ar sonrasc|Deimhniú ordaithe|Orduithe tástála|Praghas nó stoc athraithe|Teorainn sáraithe|Seoltaí san Ostair amháin|Téarma i laethanta|Lascaine luathíocaíochta|Glan
tr|Fatura adresi|Teslimat|Kullanılabilir kredi|Faturalı test siparişi|Sipariş onayı|Test siparişleri|Fiyat veya stok değişti|Kredi limiti aşıldı|Yalnız Avusturya adresleri|Ödeme süresi (gün)|Erken ödeme indirimi|Net`.split('\n').map(s=>s.split('|'));
 const wordsFor=()=>lex.find(row=>row[0]===L[0])||lex[1];
 const address=a=>[a.street,a.zip,a.city,a.country].join(' · ');
 function element(root,tag,text,id){
  const node=document.createElement(tag);node.textContent=text;
  if(id)node.id=id;
  root.append(node);return node;
 }
 function summary(root,doc){
  const w=wordsFor();
  if(doc.number){
   element(root,'h3',w[5]+' · '+doc.number);
   element(root,'small',new Date(doc.date).toLocaleString(L[0])+' · '+doc.customer);
  }
  element(root,'p',doc.name);
  for(const [label,a] of [[w[1],doc.billing],[w[2],doc.shipping]])element(root,'p',label+' · '+address(a));
  for(const line of doc.lines){
   const item=element(root,'div','');item.className='row item';
   element(item,'span',line.sku+' · '+line.name+' · '+line.qty+' × '+eur(line.gross));
   element(item,'b',eur(line.gross*line.qty));
  }
  element(root,'p',w[12]+' '+eur(doc.net)+' · '+L[19]+' '+eur(doc.tax));
  element(root,'strong',L[18]+' '+eur(doc.gross));
  if(!doc.number){
   element(root,'p',L[20]+' · '+w[10]+' '+doc.terms);
   if(doc.early)element(root,'p',w[11]+' '+doc.early/100+' % · '+w[10]+' '+doc.days);
  }
 }
 function showHistory(){
  const root=byId('orderHistory');root.replaceChildren();
  if(!shopAccount)return;
  const w=wordsFor();
  element(root,'p',w[3]+' · '+eur(shopAccount.available),'credit');
  element(root,'h3',w[6]+' ('+shopAccount.history.length+')');
  for(const doc of shopAccount.history){
   const details=element(root,'details','');
   element(details,'summary',doc.number+' · '+new Date(doc.date).toLocaleDateString(L[0])+' · '+eur(doc.gross));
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
  const w=wordsFor(),root=byId('body'),review=byId('review');
  if(!review)return;
  const picks=document.createElement('div');picks.className='delivery';review.before(picks);
  const entries=Object.entries(shopAccount.addresses);
  const billing=choose(picks,w[1],'billing',entries.filter(([,a])=>a.kind==='billing'));
  const shipping=choose(picks,w[2],'shipping',[]);
  billing.onchange=()=>{
   shipping.replaceChildren();
   for(const [i,a] of entries)if(i===billing.value||a.kind==='shipping')shipping.add(new Option(address(a),i));
  };
  billing.onchange();
  element(picks,'p',w[3]+' · '+eur(shopAccount.available));
  const alert=element(picks,'p','','orderError');alert.setAttribute('role','alert');
  const message=key=>w[({credit:8,address:9})[key]||7];
  review.onclick=async e=>{
   e.stopPropagation();
   const payload={items:count.flatMap((qty,i)=>qty?[{qty,sku:products[i][8]}]:[]),billing:billing.value,shipping:shipping.value,customer:shopAccount.customer};
   review.disabled=billing.disabled=shipping.disabled=true;
   try{
    const {quote,proof,error}=await api('quote',payload);
    if(!review.isConnected||!dialog.open)return;
    if(error){alert.textContent=message(error);return;}
    root.replaceChildren();
    byId('title').textContent=L[21];
    summary(root,quote);
    element(root,'p',L[3]);
    const problem=element(root,'p','','orderError');problem.setAttribute('role','alert');
    const back=element(root,'button',L[22],'back');
    const place=element(root,'button',w[4],'placeOrder');place.className='primary';
    const request=crypto.randomUUID();
    place.onclick=async()=>{
     place.disabled=back.disabled=byId('close').disabled=true;
     dialog.oncancel=e=>e.preventDefault();
     try{
      const answer=await api('place',{...payload,proof,request});
      if(answer.error){problem.textContent=message(answer.error);return;}
      count.fill(0);update();root.replaceChildren();
      byId('title').textContent=w[5];
      element(root,'p',L[3]);summary(root,answer.receipt);
      try{applyAccount(await api('account'));}catch{byId('accessNote').textContent=labels.find(row=>row[0]===L[0])[6];}
     }catch{
      problem.textContent=labels.find(row=>row[0]===L[0])[6];place.disabled=false;
     }finally{back.disabled=byId('close').disabled=false;dialog.oncancel=null;}
    };
   }catch{alert.textContent=labels.find(row=>row[0]===L[0])[6];}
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
