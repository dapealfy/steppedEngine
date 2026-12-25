using System;
using System.Collections.Generic;
using System.IO;
using UnityEngine;
using UnityEngine.Rendering;

namespace TerrainStudio
{
    // One shared mesh per variety and detail level, even for a whole forest.
    [ExecuteAlways]
    public sealed class StudioPlants : MonoBehaviour
    {
        [Serializable]
        public class Form
        {
            public Mesh[] levels;
            public Material material;
        }

        public Form[] forms;
        public TextAsset placements;

        class Batch
        {
            public Form form;
            public Bounds bounds;
            public Matrix4x4[] matrices;
            public float size;
        }

        readonly List<Batch> batches = new List<Batch>();
        readonly Plane[] planes = new Plane[6];
        Matrix4x4 root;

        void OnEnable() => RenderPipelineManager.beginCameraRendering += Draw;
        void OnDisable()
        {
            RenderPipelineManager.beginCameraRendering -= Draw;
            batches.Clear();
        }

        public int Prepare()
        {
            batches.Clear();
            root = transform.localToWorldMatrix;
            int total = 0;
            using var reader = new BinaryReader(new MemoryStream(placements.bytes));
            float Read() => reader.ReadSingle();
            foreach (var form in forms)
            {
                int remaining = reader.ReadInt32();
                total += remaining;
                var local = form.levels[0].bounds;
                while (remaining > 0)
                {
                    int n = reader.ReadInt32();
                    if (n <= 0 || n > 500 || n > remaining)
                        throw new InvalidDataException("Invalid plant batch size");
                    var batch = new Batch { form = form, matrices = new Matrix4x4[n] };
                    for (int i = 0; i < n; i++)
                    {
                        var point = new Vector3(Read(), Read(), Read());
                        var rotation = new Quaternion(Read(), Read(), Read(), Read());
                        var matrix = root * Matrix4x4.TRS(point, rotation, Vector3.one * Read());
                        batch.matrices[i] = matrix;
                        var scale = matrix.lossyScale;
                        float diameter = 2 * local.extents.magnitude * Mathf.Max(scale.x, Mathf.Max(scale.y, scale.z));
                        batch.size = Mathf.Max(batch.size, diameter);
                        var bounds = new Bounds(matrix.MultiplyPoint3x4(local.center), Vector3.one * diameter);
                        if (i == 0) batch.bounds = bounds;
                        else batch.bounds.Encapsulate(bounds);
                    }
                    batches.Add(batch);
                    remaining -= n;
                }
            }
            return total;
        }

        void Draw(ScriptableRenderContext context, Camera camera)
        {
            if (!placements || camera.cameraType == CameraType.Preview) return;
            if (batches.Count == 0 || root != transform.localToWorldMatrix) Prepare();
            GeometryUtility.CalculateFrustumPlanes(camera, planes);
            float projection = Mathf.Abs(camera.projectionMatrix.m11) * QualitySettings.lodBias;
            foreach (var batch in batches)
            {
                if (!GeometryUtility.TestPlanesAABB(planes, batch.bounds)) continue;
                float distance = camera.orthographic ? 1 : Mathf.Max(1, Mathf.Sqrt(batch.bounds.SqrDistance(camera.transform.position)));
                float height = 0.5f * batch.size * projection / distance;
                if (height < 0.004f) continue;
                var levels = batch.form.levels;
                int level = height > 0.24f ? 0 : height > 0.065f ? 1 : levels.Length - 1;
                var mesh = levels[Mathf.Min(level, levels.Length - 1)];
                var settings = new RenderParams(batch.form.material) {
                    camera = camera, worldBounds = batch.bounds, layer = gameObject.layer,
                    shadowCastingMode = ShadowCastingMode.On, receiveShadows = true,
                    lightProbeUsage = LightProbeUsage.Off
                };
                Graphics.RenderMeshInstanced(settings, mesh, 0, batch.matrices);
            }
        }
    }
}
