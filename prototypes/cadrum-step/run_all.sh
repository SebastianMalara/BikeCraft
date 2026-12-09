#!/bin/zsh
# Runs every case: resolve plan + reference STEP (step_ocp), cadrum STEP, OCP comparison.
HERE=${0:A:h}
ARCHIVE=${ARCHIVE:-/Volumes/Workspace/Archivio/ghostex-prove/rust-prototypes}
export ARCHIVE
for n in advanced-tubing albarda-custom-m rear-chain-braced-study mixte-curved-host-study bakfiets-bucket-study-document power-unit-mount-interface-study; do
  echo "######## $n"; $HERE/run_case.sh $n
done
# Cases built from the repo's own test helpers (extra_documents.py writes the documents):
for n in pressed-stay-dimple constant-fillet-frame custom-profile-frame rect-bend rect-taper-bend; do
  echo "######## $n"; $HERE/run_case.sh $ARCHIVE/cadrum/docs/$n.json
done
