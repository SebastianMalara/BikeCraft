# Sterzata e distanza scarpa–pneumatico

In **Forcella e cockpit → Studia la sterzata**, il campo numerico e il cursore mostrano la posa da −70° a +70°. **Analizza intervallo** calcola le pose in griglia e permette di passare alla posa peggiore osservata per ciascun piede. Si può studiare la rotazione anche senza scarpe. Per l’analisi scarpa–gomma si configurano prima le scarpe in **Trasmissione → Pedali**. L’analisi legge il progetto e la fase corrente della pedivella. La finestra non salva nuove quote e non sposta le parti nel CAD esportato.

## Modello

La rotazione rigida usa il punto superiore e la direzione ascendente dell’asse sterzo del telaio. L’angolo positivo segue la regola della mano destra. Asse ruota, corona forcella, datumi e cilindri di forcella e cockpit seguono la trasformazione. Il telaio, l’asse posteriore e i piedi restano fermi nelle coordinate del progetto. La pianta mostra il contorno proiettato esterno degli ingombri. Una sovrapposizione in pianta non determina da sola il risultato in 3D. [Visualizzazione pubblica BikeCAD](https://www.bikecad.ca/toe_overlap)

Lo pneumatico è il solido di rivoluzione del profilo poligonale risolto. Per ogni punto della scarpa si applica la rotazione inversa, poi si misura la distanza con segno dalla sezione nel piano laterale-radiale `(Y, hypot(X,Z))` centrato sul mozzo. La distanza ha lo stesso valore della distanza dalla superficie di rivoluzione nel modello. La scarpa è il [prisma convesso di studio](drivetrain-assembly.md#pedali-scarpe-e-tacchette).

Per cercare il minimo, si divide la base della scarpa in triangoli e si suddividono i prismi per priorità. La distanza di un punto testimone dà un limite superiore. Sottrarre il raggio che racchiude il prisma attorno a quel punto dà il limite inferiore, poiché la distanza con segno è 1-Lipschitz. Il calcolo si ferma alla tolleranza richiesta o al limite di 1.600 valutazioni per piede e posa. `within_tolerance` dichiara se l’intervallo ha raggiunto la tolleranza. I limiti si riferiscono alla geometria parametrica e includono un margine numerico.

Per la scansione, la griglia include −70°, 0° e +70°. Il passo effettivo è `70 / ceil(70 / passo massimo)`. Fra due campioni, la distanza cambia al più di `R × Δθ`, con `R` pari alla distanza massima di un vertice della scarpa dall’asse sterzo e `Δθ` in radianti. Si intersecano i due limiti da ciascuna coppia di campioni e si prende il minimo sull’intervallo. La posa peggiore osservata è quella del testimone con distanza minore fra i campioni.

- **Separati** indica limite inferiore positivo.
- **Sovrapposizione** indica un testimone all’interno dello pneumatico. Un valore negativo misura la distanza di quel punto dalla superficie, senza stimare la forza o lo spostamento necessario a separare i pezzi.
- **Indeterminato** indica un intervallo che include lo zero. Un passo più fine può stringere il limite angolare.

Il risultato riguarda gli ingombri del progetto. Restano fuori parafango, cinematica della pedalata durante la sterzata, inclinazione della bici, elasticità e interferenze con forcella, manubrio, mani o accessori. Questa analisi non implementa la misura di toe clearance ISO descritta nella guida BikeCAD. [Guida BikeCAD alla misura](https://bikecad.ca/iso_toe_clearance)

## CLI e MCP

`bikecraft steering progetto.json --angle-deg 20 --step-deg 5` oppure `project_steering(document, angle_deg=20, step_deg=5)`. Omettere il passo per la sola posa. Il passo massimo accettato è da 1° a 35°. Il parametro facoltativo `tolerance_mm` vale 1 mm per impostazione iniziale e accetta da 0,2 a 5 mm. Il risultato espone posa, assi, vertici, testimoni e intervalli per lato. `sweep` è nullo senza richiesta di scansione. Con una scansione e senza scarpe, campioni di distanza e risultati per piede sono vuoti.

[Prove geometriche e dei limiti](../../tests/test_steering.py)
