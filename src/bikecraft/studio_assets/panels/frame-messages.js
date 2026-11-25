// Each entry follows the language order used by Studio.
const lines = {
  "frame.topology": ["Topologia e telai speciali", "Topology and special frames", "Topologie und Sonderrahmen", "Topología y cuadros especiales", "Topologie et cadres spéciaux", "Topologia e quadros especiais"],
  "frame.topologyHint": ["Preset, nodi e studi su documenti separati", "Presets, nodes and separate study documents", "Vorlagen, Knoten und separate Studiendokumente", "Preajustes, nodos y estudios independientes", "Préréglages, nœuds et études indépendantes", "Predefinições, nós e estudos independentes"],
  "frame.seatStays": ["Foderi verticali", "Seatstays", "Sitzstreben", "Tirantes", "Haubans", "Escoras superiores"],
  "frame.chainStays": ["Foderi orizzontali", "Chainstays", "Kettenstreben", "Vainas", "Bases", "Escoras inferiores"],
  "frame.seatStaysHint": ["Lato, sezione e ponticello", "Side, section and bridge", "Seite, Querschnitt und Steg", "Lado, sección y puente", "Côté, section et pontet", "Lado, secção e ponte"],
  "frame.chainStaysHint": ["Battuta mozzo, forcellini e passaggi", "Hub spacing, dropouts and clearances", "Einbaubreite, Ausfallenden und Freiräume", "Ancho de buje, punteras y holguras", "Entraxe du moyeu, pattes et dégagements", "Largura do cubo, ponteiras e folgas"],
  "frame.mirrorBends": ["Rispecchia le pieghe sul fodero opposto", "Mirror bends to the opposite stay", "Biegungen auf die Gegenstrebe spiegeln", "Reflejar curvas en la vaina opuesta", "Reporter les cintrages en miroir sur la base opposée", "Espelhar curvas na escora oposta"],
  "frame.projectedStays": ["Il percorso esce dal piano medio degli innesti. Lo sviluppo è tridimensionale.", "The path leaves the mean attachment plane. Developed lengths are measured in 3D.", "Der Verlauf verlässt die mittlere Anschlussebene. Die Abwicklung wird in 3D gemessen.", "El recorrido sale del plano medio de los anclajes. El desarrollo se mide en 3D.", "Le tracé sort du plan moyen des attaches. La longueur développée est mesurée en 3D.", "O percurso sai do plano médio dos encaixes. O comprimento desenvolvido é medido em 3D."],
  "frame.side": ["Vista laterale", "Side elevation", "Seitenansicht", "Vista lateral", "Vue latérale", "Vista lateral"],
  "frame.plan": ["Pianta del carro", "Rear triangle plan", "Hinterbau in Draufsicht", "Planta del triángulo trasero", "Vue en plan du triangle arrière", "Vista superior do triângulo traseiro"],
  "frame.section": ["Sezione del fodero", "Stay cross-section", "Strebenquerschnitt", "Sección del tirante o vaina", "Coupe de la section", "Secção da escora"],
  "frame.sectionEdit": ["Applica sezione", "Apply section", "Querschnitt anwenden", "Aplicar sección", "Appliquer la section", "Aplicar secção"],
  "frame.tireGap": ["Passaggio gomma · limite inferiore", "Tyre clearance · lower bound", "Reifenfreiheit · Untergrenze", "Holgura del neumático · límite inferior", "Dégagement du pneu · borne inférieure", "Folga do pneu · limite inferior"],
  "frame.ringGap": ["Passaggio corone al diametro esterno · limite inferiore", "Outer chainring clearance · lower bound", "Freiraum am Kettenblattaußenrand · Untergrenze", "Holgura exterior de los platos · límite inferior", "Dégagement au bord des plateaux · borne inférieure", "Folga no bordo dos pratos · limite inferior"],
  "frame.spread": ["Scostamento laterale fra gli innesti", "Lateral offset between ends", "Seitlicher Versatz der Anschlüsse", "Desplazamiento lateral entre extremos", "Déport latéral entre extrémités", "Desvio lateral entre extremidades"],
  "frame.rise": ["Dislivello fra gli innesti", "Height difference between ends", "Höhenunterschied der Anschlüsse", "Desnivel entre extremos", "Dénivelé entre extrémités", "Desnível entre extremidades"],
  "frame.run": ["Distanza longitudinale fra gli innesti", "Longitudinal distance between ends", "Längsabstand der Anschlüsse", "Distancia longitudinal entre extremos", "Distance longitudinale entre extrémités", "Distância longitudinal entre extremidades"],
  "frame.sectionError": ["La parete deve essere positiva e inferiore al raggio.", "Wall thickness must be positive and smaller than the radius.", "Die Wandstärke muss positiv und kleiner als der Radius sein.", "El espesor debe ser positivo y menor que el radio.", "L’épaisseur doit être positive et inférieure au rayon.", "A espessura deve ser positiva e inferior ao raio."],
};
export const frameMessages = Object.fromEntries(Object.entries(lines).map(([key, values]) =>
  [key, Object.fromEntries(["it", "en", "de", "es", "fr", "pt"].map((lang, i) => [lang, values[i]]))]));
