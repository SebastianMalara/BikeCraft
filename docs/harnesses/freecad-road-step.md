# Prova STEP indipendente per il telaio road

La prova usa il file nativo e l'elenco dei corpi pubblici restituito da
`freecad-build`. Verifica l'esportazione di questo provino con il modulo
`Import` di FreeCAD e il lanciatore headless locale. È un harness di verifica
separato dalle interfacce di esportazione del prodotto.

Dalla radice del repository, con il core nativo BikeCraft e FreeCAD
disponibili, eseguire con una cartella di destinazione nuova:

```sh
mkdir -p build/freecad-road-witness
PYTHONPATH=src python -m bikecraft.cli freecad-build \
  tests/fixtures/core_contract/v1/road.json build/freecad-road-witness/road.FCStd \
  > build/freecad-road-witness/public.json
PYTHONPATH=src python docs/harnesses/freecad-road-step.py \
  build/freecad-road-witness/road.FCStd build/freecad-road-witness/public.json \
  build/freecad-road-witness/road.step > build/freecad-road-witness/step-report.json
```

L'harness controlla l'hash nativo prima e dopo, esporta solo gli oggetti
pubblici, riapre lo STEP e associa i solidi con volume e ingombri nel sistema
globale. Controlla unità millimetriche, nove nomi di prodotto più la radice,
nove solidi distinti e assenza di riferimenti e primitive ausiliarie.
Per ciascun solido controlla validità di base e BOP avanzato, volume,
ingombri ottimali, baricentro e tipi di superficie. I due chainstay
conservano superfici cilindriche e toroidali, con raggi toroidali principali
da 100 mm e raggi di sezione da 8,6 e 9,5 mm.

Su FreeCAD 1.1.4 per macOS arm64, tutti i solidi hanno superato il controllo
BOP. Gli scarti massimi sul provino sono 0,000000015 mm³ di volume,
0,0000000003 mm d'ingombro e 0,000000004 mm di baricentro. Il controllo
riguarda i singoli solidi, non interferenze fra corpi o validità di
un'unione del telaio.

Il percorso usa le preferenze locali di `Import.export` senza modificarle.
Se le preferenze cambiano nomi, unità, struttura o collocazione dei corpi,
l'harness fallisce il controllo corrispondente. Altre versioni o
configurazioni di FreeCAD richiedono una prova propria. L'hash STEP
identifica il file verificato e può cambiare a ogni esportazione.
