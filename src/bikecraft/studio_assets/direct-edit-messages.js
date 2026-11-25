const languages = ["it","en","de","es","fr","pt"];
const copy = {
  cargoBox: ["Cassone","Cargo box","Transportbox","Caja de carga","Caisse de chargement","Caixa de carga"],
  openPanel: ["Apri la scheda…","Open panel…","Panel öffnen…","Abrir el panel…","Ouvrir le panneau…","Abrir o painel…"],
  groundLimit: ["Le quote pilotanti o i blocchi impediscono questa misura a terra.","The driving dimensions or locks prevent this ground measurement.","Die steuernden Maße oder Sperren verhindern dieses Maß am Boden.","Las cotas de control o los bloqueos impiden esta medida respecto al suelo.","Les cotes pilotes ou les verrous empêchent cette mesure par rapport au sol.","As cotas de controle ou os bloqueios impedem esta medida em relação ao solo."],
  grounded: ["Posa su entrambe le ruote, inclinazione","Both wheels on the ground, frame pitch","Beide Räder am Boden, Rahmenneigung","Ambas ruedas en el suelo, inclinación","Les deux roues au sol, inclinaison","Ambas as rodas no solo, inclinação"],
  help: ["Trascina un nodo o usa Tab e le frecce. Maiusc arrotonda le quote, Esc annulla.","Drag a node or use Tab and the arrow keys. Shift snaps dimensions, Esc cancels.","Knoten ziehen oder Tab und Pfeiltasten verwenden. Umschalt rundet Maße, Esc bricht ab.","Arrastra un nodo o usa Tab y las flechas. Mayús redondea las cotas, Esc cancela.","Faites glisser un nœud ou utilisez Tab et les flèches. Maj arrondit les cotes, Échap annule.","Arraste um nó ou use Tab e as setas. Shift arredonda as cotas, Esc cancela."],
  bend: ["Punto di curvatura","Bend point","Biegepunkt","Punto de curvatura","Point de cintrage","Ponto de curvatura"],
  addBend: ["Aggiungi piega","Add bend","Biegung hinzufügen","Añadir curva","Ajouter un cintrage","Adicionar curva"],
  addCatalog: ["Copia profilo di catalogo e aggiungi piega","Copy catalog profile and add bend","Katalogprofil kopieren und Biegung hinzufügen","Copiar perfil de catálogo y añadir curva","Copier le profil du catalogue et ajouter un cintrage","Copiar perfil de catálogo e adicionar curva"],
  removeBend: ["Rimuovi piega","Remove bend","Biegung entfernen","Quitar curva","Retirer le cintrage","Remover curva"],
  noBendShort: ["Piega non prevista","Bend unavailable","Biegung nicht verfügbar","Curva no disponible","Cintrage indisponible","Curva indisponível"],
  noBend: ["Il modello di questo componente non prevede punti di curvatura.","This component model has no bend points.","Dieses Bauteilmodell hat keine Biegepunkte.","Este modelo de componente no admite puntos de curvatura.","Ce modèle de composant ne prévoit aucun point de cintrage.","Este modelo de componente não admite pontos de curvatura."],
  limit: ["Numero massimo di pieghe per questo profilo.","Maximum bends for this profile.","Maximale Anzahl an Biegungen für dieses Profil.","Máximo de curvas para este perfil.","Nombre maximal de cintrages pour ce profil.","Máximo de curvas para este perfil."],
  locked: ["Geometria bloccata.","Geometry locked.","Geometrie gesperrt.","Geometría bloqueada.","Géométrie verrouillée.","Geometria bloqueada."],
  fixedProjection: ["L’attacco tiene fermo il nodo in questa vista.","The attachment fixes this node in this view.","Der Anschluss hält den Knoten in dieser Ansicht fest.","La unión fija este nodo en esta vista.","La fixation immobilise ce nœud dans cette vue.","A ligação fixa este nó nesta vista."],
  perpendicular: ["Il nodo può muoversi solo lungo la quota pilotante.","The node can only move along its driving dimension.","Der Knoten kann sich nur entlang des steuernden Maßes bewegen.","El nodo solo puede moverse a lo largo de la cota de control.","Le nœud peut uniquement suivre la cote pilotante.","O nó só se pode mover ao longo da cota de controlo."],
  rearBehind: ["L’asse posteriore deve restare dietro il movimento centrale.","The rear axle must stay behind the bottom bracket.","Die Hinterachse muss hinter dem Tretlager bleiben.","El eje trasero debe quedar detrás del pedalier.","L’axe arrière doit rester derrière le boîtier de pédalier.","O eixo traseiro deve ficar atrás do movimento central."],
  lockedDimensions: ["Quote bloccate","Locked dimensions","Gesperrte Maße","Cotas bloqueadas","Cotes verrouillées","Cotas bloqueadas"],
  station: ["Stazione lungo il tubo","Station along tube","Position am Rohr","Posición en el tubo","Position sur le tube","Posição no tubo"],
  rise: ["Freccia","Rise","Stichhöhe","Flecha","Flèche","Flecha"],
  missingFields: ["Non definiti: {fields}","Not defined: {fields}","Nicht definiert: {fields}","Sin definir: {fields}","Non définis : {fields}","Não definidos: {fields}"],
  section: ["Sezione","Section","Querschnitt","Sección","Section","Secção"],
  path: ["Percorso","Path","Verlauf","Trayectoria","Tracé","Traçado"],
  inclinations: ["Inclinazioni","Inclinations","Neigungen","Inclinaciones","Inclinaisons","Inclinações"],
  mass: ["Massa","Mass","Masse","Masa","Masse","Massa"],
  angles: ["Inclinazioni iniziale / finale","Start / end inclination","Neigung Anfang / Ende","Inclinación inicial / final","Inclinaison début / fin","Inclinação inicial / final"],
  editShort: ["Modifica","Edit","Bearbeiten","Editar","Modifier","Editar"],
  edit: ["Modifica nella scheda…","Edit in panel…","Im Bedienfeld bearbeiten…","Editar en el panel…","Modifier dans le panneau…","Editar no painel…"],
  cuts: ["Sgolature","Miters","Gehrungen","Ingletes","Grugeages","Bocas de lobo"],
  wall: ["Spessore e rinforzi","Wall and butting","Wandstärke und Konifizierung","Espesor y conificado","Épaisseur et renforts","Espessura e reforços"],
  straight: ["Diritto","Straight","Gerade","Recto","Droit","Reto"],
};
export function directText(key) {
  const index = languages.indexOf(document.documentElement.lang.split("-")[0]);
  return copy[key][index < 0 ? 1 : index];
}
