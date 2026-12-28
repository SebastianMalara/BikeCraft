# Portare un telaio BikeCraft in SolidCraft web

SolidCraft web apre dal computer un progetto nativo o uno STEP. BikeCraft Online non genera modelli 3D: i suoi file in comune con SolidCraft sono disegni 2D.

- **Dall’app nativa:** esporta lo STEP e aprilo in SolidCraft web con **File → Open from computer**.
- **Dalla CLI:** `bikecraft build progetto.json`, con SolidCraft installato, conserva il modello nativo e lo STEP; apri uno dei due con lo stesso comando.

BikeCraft non invia il progetto a SolidCraft. [Guida all’importazione](https://docs.solidcraft.io/guide/files.html)

Storico: lo studio di fattibilità, il percorso dallo Studio JavaScript e le verifiche STEP della Self-hosted sono in questo file alla revisione `v1.6.1`.
