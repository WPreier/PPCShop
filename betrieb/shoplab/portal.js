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
 async function refresh(){
  const {person}=await api('me');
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
})();
