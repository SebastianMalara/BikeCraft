const languages = ["it","en","de","es","fr","pt"];
const copy = {
  help: ["Trascina un nodo o usa Tab e le frecce. Maiusc arrotonda le quote, Esc annulla.","Drag a node or use Tab and the arrow keys. Shift snaps dimensions, Esc cancels.","Knoten ziehen oder Tab und Pfeiltasten verwenden. Umschalt rundet Maße, Esc bricht ab.","Arrastra un nodo o usa Tab y las flechas. Mayús redondea las cotas, Esc cancela.","Faites glisser un nœud ou utilisez Tab et les flèches. Maj arrondit les cotes, Échap annule.","Arraste um nó ou use Tab e as setas. Shift arredonda as cotas, Esc cancela."],
  bend: ["Punto di curvatura","Bend point","Biegepunkt","Punto de curvatura","Point de cintrage","Ponto de curvatura"],
  addBend: ["Aggiungi punto di curvatura","Add bend point","Biegepunkt hinzufügen","Añadir punto de curvatura","Ajouter un point de cintrage","Adicionar ponto de curvatura"],
  addCatalog: ["Copia profilo di catalogo e aggiungi piega","Copy catalog profile and add bend","Katalogprofil kopieren und Biegung hinzufügen","Copiar perfil de catálogo y añadir curva","Copier le profil du catalogue et ajouter un cintrage","Copiar perfil de catálogo e adicionar curva"],
  removeBend: ["Rimuovi piega","Remove bend","Biegung entfernen","Quitar curva","Retirer le cintrage","Remover curva"],
  noBend: ["Il modello di questo componente non prevede punti di curvatura.","This component model has no bend points.","Dieses Bauteilmodell hat keine Biegepunkte.","Este modelo de componente no admite puntos de curvatura.","Ce modèle de composant ne prévoit aucun point de cintrage.","Este modelo de componente não admite pontos de curvatura."],
  limit: ["Numero massimo di pieghe per questo profilo.","Maximum bends for this profile.","Maximale Anzahl an Biegungen für dieses Profil.","Máximo de curvas para este perfil.","Nombre maximal de cintrages pour ce profil.","Máximo de curvas para este perfil."],
  locked: ["Geometria bloccata.","Geometry locked.","Geometrie gesperrt.","Geometría bloqueada.","Géométrie verrouillée.","Geometria bloqueada."],
  station: ["Stazione lungo il tubo","Station along tube","Position am Rohr","Posición en el tubo","Position sur le tube","Posição no tubo"],
  rise: ["Freccia","Rise","Stichhöhe","Flecha","Flèche","Flecha"],
  missing: ["Non definito","Not defined","Nicht definiert","No definido","Non défini","Não definido"],
  angles: ["Inclinazioni iniziale / finale","Start / end inclination","Neigung Anfang / Ende","Inclinación inicial / final","Inclinaison début / fin","Inclinação inicial / final"],
  edit: ["Modifica nella scheda…","Edit in panel…","Im Bedienfeld bearbeiten…","Editar en el panel…","Modifier dans le panneau…","Editar no painel…"],
  cuts: ["Sgolature","Miters","Gehrungen","Ingletes","Grugeages","Bocas de lobo"],
  wall: ["Spessore e rinforzi","Wall and butting","Wandstärke und Konifizierung","Espesor y conificado","Épaisseur et renforts","Espessura e reforços"],
  straight: ["Diritto","Straight","Gerade","Recto","Droit","Reto"],
};
export function directText(key) {
  const index = languages.indexOf(document.documentElement.lang.split("-")[0]);
  return copy[key][index < 0 ? 1 : index];
}
