const languages = ["it","en","de","es","fr","pt"];
const copy = {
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
