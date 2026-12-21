// Terrain Studio importer: builds the scene that Terrain Studio exported into
// Assets/TerrainStudio. Menu: Terrain Studio > Build Scene. Building again
// replaces only what it made, the "Terrain Studio" object and the Generated
// folder, and leaves everything else in the scene alone.
//
// Everything in manifest.json is already in Unity's axes (X east, Y up, Z
// north), so nothing here converts coordinates.
#if UNITY_EDITOR
using System;
using System.Collections.Generic;
using System.IO;
using UnityEditor;
using UnityEditor.PackageManager;
using UnityEditor.PackageManager.Requests;
using UnityEditor.SceneManagement;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;

namespace TerrainStudio
{
    [Serializable]
    public class Manifest
    {
        public int format;
        public float size;
        public bool hasSea;
        public float sea;
        public float lowest;
        public float highest;
        public float tileSize;
        public int tileSamples;
        public int alphamapResolution;
        public Tile[] tiles;
        public Layer[] layers;
        public float[] sunDirection;
        public float sunIntensity;
        public float[] sunColour;
        public float[] fogColour;
        public float fogDensity;
        public Model[] models;
        public Placed[] objects;
        public Probe[] probes;
        public float[] cameraEye;
        public float[] cameraTarget;
        public float fieldOfView;
    }

    [Serializable]
    public class Tile
    {
        public int x;
        public int z;
        public float[] position;
        public string heights;
        public string splat;
    }

    [Serializable]
    public class Layer
    {
        public string name;
        public string colour;
        public string normal;
        public string mask;
        public float tile;
    }

    [Serializable]
    public class Model
    {
        public string key;
        public string file;
    }

    [Serializable]
    public class Placed
    {
        public string name;
        public string model;
        public string keep;
        public float[] position;
        public float[] rotation;
        public float scale;
        public bool collides;
    }

    [Serializable]
    public class Probe
    {
        public string name;
        public float x;
        public float z;
    }

    [Serializable]
    class Report
    {
        public List<Measured> heights = new List<Measured>();
        public List<Box> objects = new List<Box>();
        public string pipeline;
        public bool gltfast;
    }

    [Serializable]
    class Measured
    {
        public string name;
        public float x;
        public float z;
        public float height;
    }

    [Serializable]
    class Box
    {
        public string name;
        public float[] min;
        public float[] max;
    }

    /// Gives textures the settings they need, as soon as they arrive.
    class Textures : AssetPostprocessor
    {
        void OnPreprocessTexture()
        {
            if (!assetPath.StartsWith(Importer.Folder + "/Layers/"))
                return;
            var importer = (TextureImporter)assetImporter;
            if (assetPath.Contains("_normal."))
                importer.textureType = TextureImporterType.NormalMap;
            if (assetPath.Contains("_mask."))
                importer.sRGBTexture = false;
            importer.maxTextureSize = 2048;
            // Ground is mostly seen at a slant; without this it blurs to its average.
            importer.anisoLevel = 16;
        }
    }

    /// Finishes a build that had to wait for glTFast to be installed.
    [InitializeOnLoad]
    static class Resume
    {
        static Resume()
        {
            if (SessionState.GetBool(Importer.Waiting, false) && Importer.HasGltfast())
            {
                SessionState.EraseBool(Importer.Waiting);
                EditorApplication.delayCall += Importer.Build;
            }
        }
    }

    public static class Importer
    {
        public const string Folder = "Assets/TerrainStudio";
        const string Generated = Folder + "/Generated";
        const string RootName = "Terrain Studio";
        const string Gltfast = "com.unity.cloud.gltfast";
        public const string Waiting = "TerrainStudio.WaitingForGltfast";

        [MenuItem("Terrain Studio/Build Scene")]
        public static void Build()
        {
            var manifest = Load();
            if (manifest == null)
                return;
            if (manifest.objects.Length > 0 && !HasGltfast())
            {
                // Models come in through glTFast. Installing it reloads the
                // scripts, and then the build carries on by itself.
                SessionState.SetBool(Waiting, true);
                Install();
                Debug.Log("Terrain Studio: installing glTFast first. The scene follows by itself.");
                return;
            }
            var old = GameObject.Find(RootName);
            if (old != null)
                UnityEngine.Object.DestroyImmediate(old);
            if (AssetDatabase.IsValidFolder(Generated))
                AssetDatabase.DeleteAsset(Generated);
            AssetDatabase.CreateFolder(Folder, "Generated");

            var root = new GameObject(RootName);
            var layers = MakeLayers(manifest);
            MakeTerrains(manifest, layers, root.transform);
            LightAndAir(manifest, root.transform);
            if (manifest.hasSea)
                MakeSea(manifest, root.transform);
            PlaceObjects(manifest, root.transform);
            AssetDatabase.SaveAssets();
            EditorSceneManager.MarkSceneDirty(root.scene);
            Debug.Log($"Terrain Studio: built {manifest.tiles.Length} tiles and {manifest.objects.Length} objects.");
        }

        static Manifest Load()
        {
            var path = Folder + "/manifest.json";
            if (!File.Exists(path))
            {
                Debug.LogError($"Terrain Studio: there is no {path}. Export from Terrain Studio first.");
                return null;
            }
            var manifest = JsonUtility.FromJson<Manifest>(File.ReadAllText(path));
            if (manifest.format != 1)
            {
                Debug.LogError($"Terrain Studio: {path} has format {manifest.format}, but this importer reads format 1. Export again.");
                return null;
            }
            return manifest;
        }

        public static bool HasGltfast()
        {
            return UnityEditor.PackageManager.PackageInfo.FindForPackageName(Gltfast) != null;
        }

        /// Adds glTFast to the project, and calls `done` with whether that worked.
        static void Install(Action<bool> done = null)
        {
            var request = Client.Add(Gltfast);
            EditorApplication.CallbackFunction follow = null;
            follow = () =>
            {
                if (!request.IsCompleted)
                    return;
                EditorApplication.update -= follow;
                var failed = request.Status == StatusCode.Failure;
                if (failed)
                    Debug.LogError("Terrain Studio: glTFast could not be installed: " + request.Error.message);
                done?.Invoke(!failed);
            };
            EditorApplication.update += follow;
        }

        static TerrainLayer[] MakeLayers(Manifest manifest)
        {
            var made = new TerrainLayer[manifest.layers.Length];
            for (var i = 0; i < made.Length; i++)
            {
                var info = manifest.layers[i];
                var layer = new TerrainLayer
                {
                    diffuseTexture = AssetDatabase.LoadAssetAtPath<Texture2D>(Folder + "/" + info.colour),
                    normalMapTexture = AssetDatabase.LoadAssetAtPath<Texture2D>(Folder + "/" + info.normal),
                    maskMapTexture = AssetDatabase.LoadAssetAtPath<Texture2D>(Folder + "/" + info.mask),
                    tileSize = new Vector2(info.tile, info.tile),
                    normalScale = 1f,
                    metallic = 0f,
                    smoothness = 1f,
                };
                AssetDatabase.CreateAsset(layer, $"{Generated}/{i} {info.name}.terrainlayer");
                made[i] = layer;
            }
            return made;
        }

        static void MakeTerrains(Manifest manifest, TerrainLayer[] layers, Transform root)
        {
            var parent = new GameObject("Terrain").transform;
            parent.SetParent(root, false);
            var samples = manifest.tileSamples;
            var cells = manifest.alphamapResolution;
            var count = layers.Length;
            foreach (var tile in manifest.tiles)
            {
                var data = new TerrainData { heightmapResolution = samples };
                data.size = new Vector3(manifest.tileSize, manifest.highest - manifest.lowest, manifest.tileSize);
                data.alphamapResolution = cells;
                // Only a TerrainData that is an asset keeps the weights of its layers.
                AssetDatabase.CreateAsset(data, $"{Generated}/Tile {tile.x} {tile.z}.asset");
                // Sixteen bits for each height, rows from the south.
                var raw = File.ReadAllBytes(Folder + "/" + tile.heights);
                var heights = new float[samples, samples];
                for (var row = 0; row < samples; row++)
                    for (var column = 0; column < samples; column++)
                    {
                        var at = (row * samples + column) * 2;
                        heights[row, column] = (raw[at] | raw[at + 1] << 8) / 65535f;
                    }
                data.SetHeights(0, 0, heights);

                // Eight shares for each cell, rows from the south.
                data.terrainLayers = layers;
                var shares = File.ReadAllBytes(Folder + "/" + tile.splat);
                var maps = new float[cells, cells, count];
                for (var row = 0; row < cells; row++)
                    for (var column = 0; column < cells; column++)
                    {
                        var at = (row * cells + column) * 8;
                        var whole = 0f;
                        for (var layer = 0; layer < count; layer++)
                            whole += shares[at + layer];
                        for (var layer = 0; layer < count; layer++)
                            maps[row, column, layer] = whole > 0 ? shares[at + layer] / whole : (layer == 0 ? 1 : 0);
                    }
                data.SetAlphamaps(0, 0, maps);
                EditorUtility.SetDirty(data);

                var made = Terrain.CreateTerrainGameObject(data);
                made.name = $"Tile {tile.x} {tile.z}";
                made.transform.SetParent(parent, false);
                made.transform.position = Vector(tile.position);
                var terrain = made.GetComponent<Terrain>();
                terrain.groupingID = 6077;
                terrain.allowAutoConnect = true;
                terrain.heightmapPixelError = 4;
                terrain.basemapDistance = 600;
                var pipeline = GraphicsSettings.currentRenderPipeline;
                if (pipeline != null && pipeline.defaultTerrainMaterial != null)
                    terrain.materialTemplate = pipeline.defaultTerrainMaterial;
            }
            Terrain.SetConnectivityDirty();
        }

        static void LightAndAir(Manifest manifest, Transform root)
        {
            var sun = new GameObject("Sun");
            sun.transform.SetParent(root, false);
            var light = sun.AddComponent<Light>();
            light.type = LightType.Directional;
            light.intensity = manifest.sunIntensity;
            light.color = new Color(manifest.sunColour[0], manifest.sunColour[1], manifest.sunColour[2]);
            light.shadows = LightShadows.Soft;
            sun.transform.rotation = Quaternion.LookRotation(-Vector(manifest.sunDirection));
            RenderSettings.sun = light;
            RenderSettings.fog = true;
            RenderSettings.fogMode = FogMode.ExponentialSquared;
            RenderSettings.fogColor = new Color(manifest.fogColour[0], manifest.fogColour[1], manifest.fogColour[2]);
            RenderSettings.fogDensity = manifest.fogDensity;

            // The studio develops light like film. ACES with a little more
            // colour comes closest; cameras need post-processing on to show it.
            var look = new GameObject("Look");
            look.transform.SetParent(root, false);
            var volume = look.AddComponent<Volume>();
            volume.isGlobal = true;
            var profile = ScriptableObject.CreateInstance<VolumeProfile>();
            profile.Add<Tonemapping>(true).mode.Override(TonemappingMode.ACES);
            profile.Add<ColorAdjustments>(true).saturation.Override(15f);
            AssetDatabase.CreateAsset(profile, Generated + "/Look.asset");
            volume.sharedProfile = profile;
        }

        static void MakeSea(Manifest manifest, Transform root)
        {
            var sea = GameObject.CreatePrimitive(PrimitiveType.Plane);
            sea.name = "Sea";
            sea.transform.SetParent(root, false);
            sea.transform.position = new Vector3(0, manifest.sea, 0);
            // A plane is 10 m wide; the sea reaches past the world.
            sea.transform.localScale = Vector3.one * manifest.size * 0.4f;
            UnityEngine.Object.DestroyImmediate(sea.GetComponent<Collider>());
            var shader = Shader.Find("Universal Render Pipeline/Lit") ?? Shader.Find("Standard");
            var water = new Material(shader) { name = "Sea" };
            water.color = new Color(0.02f, 0.12f, 0.16f);
            water.SetFloat("_Smoothness", 0.92f);
            AssetDatabase.CreateAsset(water, Generated + "/Sea.mat");
            sea.GetComponent<Renderer>().sharedMaterial = water;
        }

        static void PlaceObjects(Manifest manifest, Transform root)
        {
            var parent = new GameObject("Objects").transform;
            parent.SetParent(root, false);
            var models = new Dictionary<string, GameObject>();
            foreach (var model in manifest.models)
                models[model.key] = AssetDatabase.LoadAssetAtPath<GameObject>(Folder + "/" + model.file);
            foreach (var placed in manifest.objects)
            {
                if (!models.TryGetValue(placed.model, out var prefab) || prefab == null)
                {
                    Debug.LogWarning($"Terrain Studio: {placed.name} needs {placed.model}, which did not import.");
                    continue;
                }
                var made = (GameObject)PrefabUtility.InstantiatePrefab(prefab, parent);
                if (!string.IsNullOrEmpty(placed.keep))
                {
                    // A file can hold several objects; only one of them is this one.
                    PrefabUtility.UnpackPrefabInstance(made, PrefabUnpackMode.Completely, InteractionMode.AutomatedAction);
                    foreach (var renderer in made.GetComponentsInChildren<Renderer>())
                    {
                        var kept = false;
                        for (var at = renderer.transform; at != null; at = at.parent)
                        {
                            kept |= at.name == placed.keep;
                            if (at == made.transform)
                                break;
                        }
                        if (!kept && renderer.gameObject != made)
                            UnityEngine.Object.DestroyImmediate(renderer.gameObject);
                    }
                }
                made.name = placed.name;
                var r = placed.rotation;
                made.transform.SetPositionAndRotation(Vector(placed.position), new Quaternion(r[0], r[1], r[2], r[3]));
                made.transform.localScale = Vector3.one * placed.scale;
                var solid = AddLevels(made);
                if (placed.collides)
                    foreach (var filter in solid.GetComponentsInChildren<MeshFilter>())
                        filter.gameObject.AddComponent<MeshCollider>().sharedMesh = filter.sharedMesh;
            }
        }

        /// Children called LOD0, LOD1 and so on are the same thing for different
        /// distances. Returns what one should bump into: the second of them, which
        /// has walls and floors but no window frames, or everything if there are none.
        static GameObject AddLevels(GameObject made)
        {
            // How much of the screen's height each covers before the next takes over.
            var shares = new[] { 0.80f, 0.30f, 0.02f };
            var levels = new List<LOD>();
            Transform second = null;
            for (var index = 0; index < shares.Length; index++)
            {
                Transform level = null;
                foreach (var child in made.GetComponentsInChildren<Transform>())
                    if (child.name == "LOD" + index)
                        level = child;
                if (level == null)
                    break;
                if (index == 1)
                    second = level;
                levels.Add(new LOD(shares[index], level.GetComponentsInChildren<Renderer>()));
            }
            if (levels.Count < 2)
                return made;
            // The coarsest one stays until it is too small to see.
            var last = levels[levels.Count - 1];
            last.screenRelativeTransitionHeight = shares[shares.Length - 1];
            levels[levels.Count - 1] = last;
            var group = made.AddComponent<LODGroup>();
            group.SetLODs(levels.ToArray());
            group.RecalculateBounds();
            return second.gameObject;
        }

        static Vector3 Vector(float[] numbers)
        {
            return new Vector3(numbers[0], numbers[1], numbers[2]);
        }

        // For tests and other programs, without a window.

        /// Measures what was built, for comparing it with the studio: heights at
        /// the manifest's probes and the bounds of every object.
        public static void Check()
        {
            var manifest = Load();
            var report = new Report
            {
                pipeline = GraphicsSettings.currentRenderPipeline != null ? GraphicsSettings.currentRenderPipeline.name : "built-in",
                gltfast = HasGltfast(),
            };
            foreach (var probe in manifest.probes)
            {
                var at = new Vector3(probe.x, 0, probe.z);
                foreach (var terrain in Terrain.activeTerrains)
                {
                    var corner = terrain.transform.position;
                    var size = terrain.terrainData.size;
                    if (at.x < corner.x || at.x > corner.x + size.x || at.z < corner.z || at.z > corner.z + size.z)
                        continue;
                    var height = terrain.SampleHeight(at) + corner.y;
                    report.heights.Add(new Measured { name = probe.name, x = probe.x, z = probe.z, height = height });
                    break;
                }
            }
            var objects = GameObject.Find(RootName + "/Objects");
            if (objects != null)
                foreach (Transform child in objects.transform)
                {
                    var renderers = child.GetComponentsInChildren<Renderer>();
                    if (renderers.Length == 0)
                        continue;
                    var bounds = renderers[0].bounds;
                    foreach (var renderer in renderers)
                        bounds.Encapsulate(renderer.bounds);
                    report.objects.Add(new Box
                    {
                        name = child.name,
                        min = new[] { bounds.min.x, bounds.min.y, bounds.min.z },
                        max = new[] { bounds.max.x, bounds.max.y, bounds.max.z },
                    });
                }
            File.WriteAllText(Folder + "/report.json", JsonUtility.ToJson(report, true));
        }

        /// Takes a picture through the manifest's camera.
        public static void Photograph(string path, int width, int height)
        {
            var manifest = Load();
            var holder = new GameObject("Terrain Studio camera");
            var camera = holder.AddComponent<Camera>();
            var eye = Vector(manifest.cameraEye);
            holder.transform.SetPositionAndRotation(eye, Quaternion.LookRotation(Vector(manifest.cameraTarget) - eye));
            camera.fieldOfView = manifest.fieldOfView;
            camera.nearClipPlane = 0.5f;
            camera.farClipPlane = manifest.size * 4;
            camera.GetUniversalAdditionalCameraData().renderPostProcessing = true;
            var target = new RenderTexture(width, height, 24);
            camera.targetTexture = target;
            // Right after building, Unity draws its first frame with the same
            // pictures on everything. Nobody sees that one.
            camera.Render();
            camera.Render();
            RenderTexture.active = target;
            var picture = new Texture2D(width, height, TextureFormat.RGB24, false);
            picture.ReadPixels(new Rect(0, 0, width, height), 0, 0);
            picture.Apply();
            File.WriteAllBytes(path, picture.EncodeToPNG());
            RenderTexture.active = null;
            camera.targetTexture = null;
            UnityEngine.Object.DestroyImmediate(target);
            UnityEngine.Object.DestroyImmediate(holder);
        }

        /// Installs glTFast and quits, for `-batchmode -executeMethod`.
        public static void InstallFromCommandLine()
        {
            if (HasGltfast())
            {
                EditorApplication.Exit(0);
                return;
            }
            Install(worked => EditorApplication.Exit(worked ? 0 : 1));
        }

        /// Builds the scene in a new one, measures it, photographs it to the
        /// path after `-photo`, saves it and quits, for `-batchmode -executeMethod`.
        public static void TestFromCommandLine()
        {
            try
            {
                var arguments = Environment.GetCommandLineArgs();
                var photo = Array.IndexOf(arguments, "-photo");
                var scene = EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
                Build();
                Check();
                if (photo >= 0 && photo + 1 < arguments.Length)
                    Photograph(arguments[photo + 1], 1280, 800);
                EditorSceneManager.SaveScene(scene, Folder + "/Terrain Studio test.unity");
                EditorApplication.Exit(0);
            }
            catch (Exception problem)
            {
                Debug.LogException(problem);
                EditorApplication.Exit(1);
            }
        }
    }
}
#endif
