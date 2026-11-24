// Panel fragments use message ID -> {it, en, de, es, fr, pt}. Contributions
// are static imports so language selection stays synchronous, including offline.
const navigationMessages = {
  "strip.headset": {"it": "Serie sterzo", "en": "Headset", "de": "Steuersatz", "es": "Dirección", "fr": "Jeu de direction", "pt": "Caixa de direção"},
  "strip.seatpost": {"it": "Reggisella", "en": "Seatpost", "de": "Sattelstütze", "es": "Tija", "fr": "Tige de selle", "pt": "Espigão de selim"},
  "strip.loads": {"it": "Masse", "en": "Mass", "de": "Massen", "es": "Masas", "fr": "Masses", "pt": "Massas"},
  "strip.tubes": {"it": "Tubi", "en": "Tubes", "de": "Rohre", "es": "Tubos", "fr": "Tubes", "pt": "Tubos"},
  "strip.seatStays": {"it": "Foderi verticali", "en": "Seat stays", "de": "Sitzstreben", "es": "Tirantes", "fr": "Haubans", "pt": "Escoras superiores"},
  "strip.chainStays": {"it": "Foderi orizzontali", "en": "Chain stays", "de": "Kettenstreben", "es": "Vainas", "fr": "Bases", "pt": "Escoras inferiores"},
  "strip.cockpitSeating": {"it": "Guida e seduta", "en": "Steering and seating", "de": "Lenkung und Sitz", "es": "Dirección y asiento", "fr": "Direction et assise", "pt": "Direção e assento"},
  "strip.runningGear": {"it": "Ruote e trasmissione", "en": "Wheels and drivetrain", "de": "Laufräder und Antrieb", "es": "Ruedas y transmisión", "fr": "Roues et transmission", "pt": "Rodas e transmissão"},
  "strip.equipmentProject": {"it": "Equipaggiamento e progetto", "en": "Equipment and project", "de": "Ausstattung und Projekt", "es": "Equipo y proyecto", "fr": "Équipement et projet", "pt": "Equipamento e projeto"},
  "strip.accessories": {"it": "Borracce e accessori", "en": "Bottles and accessories", "de": "Flaschen und Zubehör", "es": "Bidones y accesorios", "fr": "Bidons et accessoires", "pt": "Bidões e acessórios"},
  "strip.openControls": {"it": "Apri i controlli in {panel}", "en": "Open controls in {panel}", "de": "Bedienelemente in {panel} öffnen", "es": "Abrir los controles en {panel}", "fr": "Ouvrir les réglages dans {panel}", "pt": "Abrir os controlos em {panel}"},
};

export const panelMessages = {
  ...navigationMessages,
  // Add frameMessages, mountedMessages and equipmentMessages here as they arrive.
};
