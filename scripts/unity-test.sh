#!/bin/zsh
# Proves the Unity export: exports a world, builds it in a Unity project with
# URP in batch mode, and compares what Unity measures with what the studio
# expects. Pictures from both end up next to each other in the output folder.
#
#   scripts/unity-test.sh [WORLD] [UNITY PROJECT] [OUTPUT]
#
# WORLD is lopsided (the default), valley, island, coast or a project folder.
# The Unity project is made from the Editor's URP template if it isn't there.
# CAMERA="--eye X,Y,Z --target X,Y,Z" chooses the camera for the pictures.
set -e -o pipefail
cd "${0:A:h}/.."
world=${1:-lopsided}
project=${2:-$HOME/Documents/Terrain Studio/Unity test}
out=${3:-$(mktemp -d)}
editor=/Applications/Unity/Hub/Editor/6000.7.1f1/Unity.app
unity=$editor/Contents/MacOS/Unity
template=$editor/Contents/Resources/PackageManager/ProjectTemplates/com.unity.template.urp-blank-17.3.2.tgz
mkdir -p "$out"

case $world in
  lopsided) camera=(--eye -150,+160,250 --target 380,+0,-380) ;;
  *) camera=() ;;
esac
[[ -n $CAMERA ]] && camera=(${=CAMERA})
target/release/terrain-studio --screenshot "$out/studio.png" --unity "$out" --world "$world" --size 1280x800 $camera

if [[ ! -d "$project/Assets" ]]; then
  echo "making a Unity project in $project"
  unpacked=$(mktemp -d)
  tar -xzf "$template" -C "$unpacked"
  mkdir -p "$project"
  cp -R "$unpacked/package/ProjectData~/." "$project/"
  rm -rf "$unpacked"
fi
rm -rf "$project/Assets/TerrainStudio" "$project/Assets/TerrainStudio.meta"
cp -R "$out/TerrainStudio" "$project/Assets/"

echo "installing glTFast"
"$unity" -batchmode -projectPath "$project" -executeMethod TerrainStudio.Importer.InstallFromCommandLine -logFile "$out/install.log" || { tail -30 "$out/install.log"; exit 1; }
echo "building the scene"
"$unity" -batchmode -projectPath "$project" -executeMethod TerrainStudio.Importer.TestFromCommandLine -photo "$out/unity.png" -logFile "$out/build.log" || { grep -E "error|Exception" "$out/build.log" | head -30; exit 1; }
python3 scripts/unity-compare.py "$out/TerrainStudio/expected.json" "$project/Assets/TerrainStudio/report.json"
echo "pictures: $out/studio.png and $out/unity.png"
