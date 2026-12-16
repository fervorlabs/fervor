# Fervor PGO profile

`fervor.proftext` is the profile the release workflow builds the engine
with when it is run with `pgo=use`: the counts of a training build
(`pgo=train`) over a play session after the shaders were prepared, merged
with `llvm-profdata merge --text`. The training build appends the whole
count every 30 s, so only the last of those (the full session) is merged.
Nothing here is code.
