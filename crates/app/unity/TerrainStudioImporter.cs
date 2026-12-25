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
        public int plantCount;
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
        public Road[] roads;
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
    public class Road
    {
        public RoadPoint[] points;
        public bool path;
    }

    [Serializable]
    public class RoadPoint
    {
        public float[] left;
        public float[] right;
        public uint marks;
        public float along;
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
            if (assetPath.StartsWith(Importer.Folder + "/Surface/"))
            {
                var surface = (TextureImporter)assetImporter;
                surface.wrapMode = TextureWrapMode.Clamp;
                surface.anisoLevel = 16;
                surface.maxTextureSize = 2048;
                surface.textureCompression = TextureImporterCompression.CompressedHQ;
                return;
            }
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
            HasSurface(manifest);
            var old = GameObject.Find(RootName);
            if (old != null)
                UnityEngine.Object.DestroyImmediate(old);
            if (AssetDatabase.IsValidFolder(Generated))
                AssetDatabase.DeleteAsset(Generated);
            AssetDatabase.CreateFolder(Folder, "Generated");

            var root = new GameObject(RootName);
            var layers = MakeLayers(manifest);
            MakeTerrains(manifest, layers, root.transform);
            MakeRoads(manifest, root.transform);
            MakeStructures(root.transform);
            LightAndAir(manifest, root.transform);
            if (manifest.hasSea)
                MakeSea(manifest, root.transform);
            PlaceObjects(manifest, root.transform);
            MakePlants(manifest, root.transform);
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

        [Serializable]
        class SurfaceInfo
        {
            public float size, lowest, highest;
            public int samples, across;
        }

        static bool HasSurface(Manifest manifest)
        {
            var file = Folder + "/Surface/surface.json";
            if (!File.Exists(file)) return false;
            var info = JsonUtility.FromJson<SurfaceInfo>(File.ReadAllText(file));
            if (info.samples != manifest.tileSamples || info.across * info.across != manifest.tiles.Length ||
                info.size != manifest.size || Mathf.Abs(info.lowest - manifest.lowest) > .01f ||
                Mathf.Abs(info.highest - manifest.highest) > .01f)
                throw new InvalidDataException("Surface maps belong to another terrain. Re-export from the same world.");
            foreach (var tile in manifest.tiles)
            {
                var path = $"{Folder}/Surface/{tile.x} {tile.z}";
                if (!AssetDatabase.LoadAssetAtPath<Texture2D>(path + ".png") ||
                    new FileInfo(path + ".bytes").Length != 2L * info.samples * info.samples)
                    throw new InvalidDataException("Incomplete surface tile " + path);
            }
            return true;
        }

        // Rebuild terrain only. Keep the old height assets and the original scene intact.
        [MenuItem("Terrain Studio/Refresh Ground")]
        public static void RefreshGround()
        {
            var manifest = Load();
            var root = GameObject.Find(RootName);
            if (manifest == null || !root || !HasSurface(manifest))
                throw new InvalidOperationException("Open a built Terrain Studio scene with exported Surface maps first.");
            var original = root.transform.Find("Terrain");
            if (!original || original.childCount != manifest.tiles.Length)
                throw new InvalidOperationException("The open scene has a different terrain grid.");
            var layers = new TerrainLayer[manifest.layers.Length];
            for (int i = 0; i < layers.Length; i++)
            {
                layers[i] = AssetDatabase.LoadAssetAtPath<TerrainLayer>($"{Generated}/{i} {manifest.layers[i].name}.terrainlayer");
                if (!layers[i]) throw new InvalidDataException("Missing terrain layer " + manifest.layers[i].name);
            }
            var folder = AssetDatabase.GUIDToAssetPath(AssetDatabase.CreateFolder(Folder, "Ground"));
            if (string.IsNullOrEmpty(folder)) throw new IOException("Cannot create ground assets.");
            MakeTerrains(manifest, layers, root.transform, folder);
            UnityEngine.Object.DestroyImmediate(original.gameObject);
            Terrain.SetConnectivityDirty();
            AssetDatabase.SaveAssets();
            EditorSceneManager.MarkSceneDirty(root.scene);
        }

        static void MakeTerrains(Manifest manifest, TerrainLayer[] layers, Transform root, string destination = Generated)
        {
            var parent = new GameObject("Terrain").transform;
            parent.SetParent(root, false);
            var samples = manifest.tileSamples;
            var cells = manifest.alphamapResolution;
            var count = layers.Length;
            var baked = HasSurface(manifest);
            var total = count + (baked ? 1 : 0);
            foreach (var tile in manifest.tiles)
            {
                var data = new TerrainData { heightmapResolution = samples };
                data.size = new Vector3(manifest.tileSize, manifest.highest - manifest.lowest, manifest.tileSize);
                data.alphamapResolution = cells;
                // Only a TerrainData that is an asset keeps the weights of its layers.
                AssetDatabase.CreateAsset(data, $"{destination}/Tile {tile.x} {tile.z}.asset");
                // Sixteen bits for each height, rows from the south.
                var raw = File.ReadAllBytes(Folder + "/" + tile.heights);
                var path = $"{Folder}/Surface/{tile.x} {tile.z}";
                var offsets = baked ? File.ReadAllBytes(path + ".bytes") : null;
                var heights = new float[samples, samples];
                for (var row = 0; row < samples; row++)
                    for (var column = 0; column < samples; column++)
                    {
                        var at = (row * samples + column) * 2;
                        float baseHeight = (raw[at] | raw[at + 1] << 8) / 65535f;
                        float delta = baked ? BitConverter.ToInt16(offsets, at) * .001f : 0;
                        heights[row, column] = Mathf.Clamp01(baseHeight + delta / data.size.y);
                    }
                data.SetHeights(0, 0, heights);

                // Eight shares for each cell, rows from the south.
                var tileLayers = new TerrainLayer[total];
                Array.Copy(layers, tileLayers, count);
                if (baked)
                {
                    var surface = new TerrainLayer {
                        diffuseTexture = AssetDatabase.LoadAssetAtPath<Texture2D>(path + ".png"),
                        tileSize = new Vector2(manifest.tileSize, manifest.tileSize),
                        smoothness = .08f
                    };
                    AssetDatabase.CreateAsset(surface, $"{destination}/Surface {tile.x} {tile.z}.terrainlayer");
                    tileLayers[count] = surface;
                }
                data.terrainLayers = tileLayers;
                var shares = File.ReadAllBytes(Folder + "/" + tile.splat);
                var maps = new float[cells, cells, total];
                for (var row = 0; row < cells; row++)
                    for (var column = 0; column < cells; column++)
                    {
                        var at = (row * cells + column) * 8;
                        var whole = 0f;
                        for (var layer = 0; layer < count; layer++)
                            whole += shares[at + layer];
                        // Preserve close-up texture and normals from the original editable layers.
                        float detail = baked ? .18f : 1f;
                        for (var layer = 0; layer < count; layer++)
                            maps[row, column, layer] = detail * (whole > 0 ? shares[at + layer] / whole : (layer == 0 ? 1 : 0));
                        if (baked) maps[row, column, count] = 1f - detail;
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
                terrain.heightmapPixelError = 1;
                terrain.drawInstanced = true;
                terrain.basemapDistance = 1600;
                data.baseMapResolution = cells;
                var pipeline = GraphicsSettings.currentRenderPipeline;
                if (pipeline != null && pipeline.defaultTerrainMaterial != null)
                    terrain.materialTemplate = pipeline.defaultTerrainMaterial;
            }
            Terrain.SetConnectivityDirty();
        }

        static void MakeRoads(Manifest manifest, Transform root)
        {
            if (manifest.roads == null || manifest.roads.Length == 0) return;
            var parent = new GameObject("Roads").transform;
            parent.SetParent(root, false);
            var shader = Shader.Find("Universal Render Pipeline/Lit") ?? Shader.Find("Standard");
            var material = new Material(shader) { name = "Road surface" };
            material.SetFloat("_Smoothness", 0.08f);
            material.color = new Color(.68f, .69f, .71f);
            material.SetTexture("_BaseMap", AssetDatabase.LoadAssetAtPath<Texture2D>(Folder + "/Layers/Road_colour.png"));
            material.SetTexture("_BumpMap", AssetDatabase.LoadAssetAtPath<Texture2D>(Folder + "/Layers/Road_normal.jpg"));
            material.EnableKeyword("_NORMALMAP");
            AssetDatabase.CreateAsset(material, Generated + "/Road surface.mat");
            var paint = new Material(shader) { name = "Road paint", color = new Color(.88f, .86f, .77f) };
            paint.SetFloat("_Smoothness", 0.05f);
            AssetDatabase.CreateAsset(paint, Generated + "/Road paint.mat");
            for (var n = 0; n < manifest.roads.Length; n++)
            {
                var road = manifest.roads[n];
                if (road.points == null || road.points.Length < 2) continue;
                var vertices = new Vector3[road.points.Length * 2];
                var triangles = new int[(road.points.Length - 1) * 6];
                for (var i = 0; i < road.points.Length; i++)
                {
                    vertices[2 * i] = Vector(road.points[i].left);
                    vertices[2 * i + 1] = Vector(road.points[i].right);
                    if (i == road.points.Length - 1) continue;
                    var v = 2 * i;
                    var t = 6 * i;
                    triangles[t] = v; triangles[t + 1] = v + 2; triangles[t + 2] = v + 1;
                    triangles[t + 3] = v + 1; triangles[t + 4] = v + 2; triangles[t + 5] = v + 3;
                }
                var uv = Array.ConvertAll(vertices, v => new Vector2(v.x, v.z) / 2.2f);
                var mesh = new Mesh { name = $"Road {n}", indexFormat = IndexFormat.UInt32, vertices = vertices, uv = uv, triangles = triangles };
                mesh.RecalculateNormals();
                mesh.RecalculateTangents();
                mesh.RecalculateBounds();
                AssetDatabase.CreateAsset(mesh, $"{Generated}/Road {n}.asset");
                var made = new GameObject($"Road {n}");
                made.transform.SetParent(parent, false);
                // Keep the strip and its markings clear of Unity's coarser
                // terrain triangles without lifting them above the kerb.
                made.transform.localPosition = Vector3.up * .04f;
                made.AddComponent<MeshFilter>().sharedMesh = mesh;
                made.AddComponent<MeshRenderer>().sharedMaterial = material;
                var paintVertices = new List<Vector3>();
                var paintTriangles = new List<int>();
                for (var i = 0; i < road.points.Length - 1; i++)
                {
                    var a = road.points[i];
                    var b = road.points[i + 1];
                    var l0 = Vector(a.left); var r0 = Vector(a.right);
                    var l1 = Vector(b.left); var r1 = Vector(b.right);
                    void Stripe(float from, float to)
                    {
                        var start = paintVertices.Count;
                        var lift = Vector3.up * 0.025f;
                        paintVertices.Add(Vector3.Lerp(l0, r0, from) + lift);
                        paintVertices.Add(Vector3.Lerp(l0, r0, to) + lift);
                        paintVertices.Add(Vector3.Lerp(l1, r1, from) + lift);
                        paintVertices.Add(Vector3.Lerp(l1, r1, to) + lift);
                        paintTriangles.AddRange(new[] { start, start + 2, start + 1, start + 1, start + 2, start + 3 });
                    }
                    var width = Vector3.Distance(l0, r0);
                    var centreWidth = Mathf.Min(0.11f / Mathf.Max(width, .1f), .1f);
                    if ((a.marks & 2) != 0 || ((a.marks & 1) != 0 && a.along % 8f < 3f))
                        Stripe(.5f - centreWidth * .5f, .5f + centreWidth * .5f);
                    if ((a.marks & 4) != 0 && width > 1f)
                        for (var x = .5f; x < width - .5f; x += 1f)
                            Stripe(x / width, Mathf.Min(x + .5f, width - .5f) / width);
                    if ((a.marks & 8) != 0) Stripe(.05f, .48f);
                    if ((a.marks & 16) != 0) Stripe(.52f, .95f);
                }
                if (paintTriangles.Count > 0)
                {
                    var markings = new Mesh { name = $"Road markings {n}", indexFormat = IndexFormat.UInt32 };
                    markings.SetVertices(paintVertices);
                    markings.SetTriangles(paintTriangles, 0);
                    markings.RecalculateNormals(); markings.RecalculateBounds();
                    AssetDatabase.CreateAsset(markings, $"{Generated}/Road markings {n}.asset");
                    var lines = new GameObject("Markings");
                    lines.transform.SetParent(made.transform, false);
                    lines.AddComponent<MeshFilter>().sharedMesh = markings;
                    lines.AddComponent<MeshRenderer>().sharedMaterial = paint;
                }
            }
        }

        static void MakeStructures(Transform root)
        {
            var path = Folder + "/structures.bytes";
            if (!File.Exists(path)) return;
            using (var reader = new BinaryReader(File.OpenRead(path)))
            {
                var count = reader.ReadInt32();
                var indexCount = reader.ReadInt32();
                if (count == 0 || indexCount == 0) return;
                var vertices = new Vector3[count];
                var kinds = new uint[count];
                for (var i = 0; i < count; i++)
                {
                    vertices[i] = new Vector3(reader.ReadSingle(), reader.ReadSingle(), reader.ReadSingle());
                    kinds[i] = reader.ReadUInt32() & 255;
                }
                var groups = new List<int>[12];
                for (var i = 0; i < groups.Length; i++) groups[i] = new List<int>();
                for (var i = 0; i < indexCount; i += 3)
                {
                    var a = reader.ReadInt32(); var b = reader.ReadInt32(); var c = reader.ReadInt32();
                    var group = groups[Math.Min((int)kinds[a], groups.Length - 1)];
                    group.Add(a); group.Add(b); group.Add(c);
                }
                var colours = new[] {
                    new Color(.28f,.28f,.27f), new Color(.46f,.45f,.42f), new Color(.36f,.36f,.34f),
                    new Color(.48f,.46f,.42f), new Color(.65f,.64f,.60f), new Color(.36f,.37f,.38f),
                    Color.white, new Color(.45f,.44f,.40f), new Color(.47f,.32f,.25f),
                    new Color(.38f,.37f,.34f), new Color(.25f,.22f,.15f), new Color(.35f,.32f,.28f)
                };
                var shader = Shader.Find("Universal Render Pipeline/Lit") ?? Shader.Find("Standard");
                var materials = new Material[groups.Length];
                var mesh = new Mesh { name = "Road structures", indexFormat = IndexFormat.UInt32, vertices = vertices, subMeshCount = groups.Length };
                for (var i = 0; i < groups.Length; i++)
                {
                    mesh.SetTriangles(groups[i], i);
                    materials[i] = new Material(shader) { name = $"Road structure {i}", color = colours[i] };
                    materials[i].SetFloat("_Smoothness", 0.08f);
                    AssetDatabase.CreateAsset(materials[i], $"{Generated}/Road structure {i}.mat");
                }
                mesh.RecalculateNormals();
                mesh.RecalculateBounds();
                AssetDatabase.CreateAsset(mesh, Generated + "/Road structures.asset");
                var made = new GameObject("Kerbs, pavements and bridges");
                made.transform.SetParent(root, false);
                made.AddComponent<MeshFilter>().sharedMesh = mesh;
                made.AddComponent<MeshRenderer>().sharedMaterials = materials;
            }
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
            // Preserve skylight on walls facing away from the sun.
            RenderSettings.ambientMode = AmbientMode.Trilight;
            RenderSettings.ambientSkyColor = new Color(.71f, .77f, .85f);
            RenderSettings.ambientEquatorColor = new Color(.62f, .61f, .59f);
            RenderSettings.ambientGroundColor = new Color(.40f, .37f, .32f);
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

        static void MakePlants(Manifest manifest, Transform root)
        {
            if (manifest.plantCount == 0) return;
            var shader = AssetDatabase.LoadAssetAtPath<Shader>(Folder + "/StudioPlants.shader");
            var forms = new List<StudioPlants.Form>();
            using var reader = new BinaryReader(File.OpenRead(Folder + "/PlantModels.bytes"));
            while (reader.BaseStream.Position < reader.BaseStream.Length)
            {
                int count = reader.ReadInt32(), side = reader.ReadInt32(), layers = reader.ReadInt32();
                var textures = new Texture2DArray(side, side, layers, TextureFormat.BC7, true, false);
                for (int layer = 0; layer < layers; layer++)
                {
                    int slot = reader.ReadByte();
                    var data = reader.ReadBytes(reader.ReadInt32());
                    int offset = 0;
                    for (int mip = 0; mip < textures.mipmapCount; mip++)
                    {
                        int blocks = Mathf.Max(1, (side >> mip) / 4);
                        textures.SetPixelData(data, mip, slot, offset);
                        offset += blocks * blocks * 16;
                    }
                    if (offset != data.Length) throw new InvalidDataException("Invalid plant texture");
                }
                textures.Apply(false, true);
                AssetDatabase.CreateAsset(textures, $"{Generated}/Leaves {forms.Count}.asset");
                var material = new Material(shader) { enableInstancing = true };
                material.SetTexture("_Leaves", textures);
                AssetDatabase.CreateAsset(material, $"{Generated}/Plants {forms.Count}.mat");
                for (int f = 0; f < count; f++)
                {
                    var levels = new Mesh[reader.ReadInt32()];
                    for (int l = 0; l < levels.Length; l++)
                    {
                        var mesh = PlantMesh(reader);
                        AssetDatabase.CreateAsset(mesh, $"{Generated}/Plant {forms.Count} LOD{l}.asset");
                        levels[l] = mesh;
                    }
                    forms.Add(new StudioPlants.Form { levels = levels, material = material });
                }
            }
            var holder = new GameObject("Vegetation");
            holder.transform.SetParent(root, false);
            var plants = holder.AddComponent<StudioPlants>();
            plants.forms = forms.ToArray();
            plants.placements = AssetDatabase.LoadAssetAtPath<TextAsset>(Folder + "/Plants.bytes");
            if (plants.Prepare() != manifest.plantCount)
                throw new InvalidDataException("Plant count differs from manifest");
            Debug.Log($"Terrain Studio: {manifest.plantCount} plants in {forms.Count} forms.");
        }

        // studio_assets::mesh::Packed, 32 bytes per vertex. Unlike glTFast,
        // these meshes need only the south-to-north reflection.
        static Mesh PlantMesh(BinaryReader reader)
        {
            int n = reader.ReadInt32(), solid = reader.ReadInt32(), cutout = reader.ReadInt32();
            var points = new Vector3[n];
            var normals = new Vector3[n];
            var uv = new Vector4[n];
            var colors = new Color32[n];
            for (int i = 0; i < n; i++)
            {
                points[i] = new Vector3(reader.ReadSingle(), reader.ReadSingle(), -reader.ReadSingle());
                normals[i] = new Vector3(reader.ReadSByte(), reader.ReadSByte(), -reader.ReadSByte()).normalized;
                reader.ReadByte();
                uv[i].x = Mathf.HalfToFloat(reader.ReadUInt16());
                uv[i].y = Mathf.HalfToFloat(reader.ReadUInt16());
                colors[i] = new Color32(reader.ReadByte(), reader.ReadByte(), reader.ReadByte(), reader.ReadByte());
                reader.ReadUInt32(); // wind
                uv[i].z = reader.ReadUInt32() & 255;
            }
            var indices = new int[solid + cutout];
            for (int i = 0; i < indices.Length; i++)
            {
                int index = reader.ReadInt32();
                indices[indices.Length - 1 - i] = index;
                if (i >= solid) uv[index].w = 0.5f;
            }
            var mesh = new Mesh { indexFormat = IndexFormat.UInt32, vertices = points, normals = normals, colors32 = colors };
            mesh.SetUVs(0, uv);
            mesh.triangles = indices;
            return mesh;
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
            var shares = new[] { 0.88f, 0.45f, 0.16f, 0.01f };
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
            var rendering = camera.GetUniversalAdditionalCameraData();
            rendering.renderPostProcessing = true;
            rendering.antialiasing = AntialiasingMode.SubpixelMorphologicalAntiAliasing;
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
