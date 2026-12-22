# LIST of "label bin project", one at a time
S=/tmp/claude-0/s/617876970898/scratchpad; export OPENCHUCK_STEP_WORKER=/home/user/OpenChuckCAM/target/release/openchuck-step-worker
while read l b p; do $S/bin/$b $l $S/p/$p >> $S/final.tsv 2>$S/final.err; done
