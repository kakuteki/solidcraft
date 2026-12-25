set -e
cargo build --profile ci -p solidcraft-cli
C=$(ls target/ci/solidcraft-cli); 
python3 probe/sum.py $C probe/p probe/g
for t in space2 hinge_surface stairs_x flat0_y0.01; done
