import { useEffect, useRef, useState } from "react";
import * as THREE from "three";
import { api } from "../api";
import type { CharacterRenderScene } from "../types";

interface Character3DViewerProps {
  characterSha: string;
  weaponSet?: 1 | 2;
  transmuteOverrides?: Record<string, string | null>;
  speculative?: {
    isMale: boolean;
    equippedItems: Record<string, string>;
  };
  embedded?: boolean;
}

export function Character3DViewer({
  characterSha,
  weaponSet,
  transmuteOverrides,
  speculative,
  embedded = false,
}: Character3DViewerProps) {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const [sceneData, setSceneData] = useState<CharacterRenderScene | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [autoRotate, setAutoRotate] = useState(!embedded);
  const autoRotateRef = useRef(!embedded);
  const resetViewRef = useRef<(() => void) | null>(null);
  const nudgeYawRef = useRef<((delta: number) => void) | null>(null);

  useEffect(() => {
    autoRotateRef.current = autoRotate;
  }, [autoRotate]);

  const overridesKey = transmuteOverrides ? JSON.stringify(transmuteOverrides) : "";
  const speculativeKey = speculative
    ? `${speculative.isMale ? "m" : "f"}:${JSON.stringify(speculative.equippedItems)}`
    : "";

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    const req = speculative
      ? api.getSpeculativeRenderScene(speculative.isMale, speculative.equippedItems)
      : api.getCharacterRenderScene(weaponSet, transmuteOverrides);
    req
      .then((res) => {
        if (!cancelled) setSceneData(res);
      })
      .catch((err) => {
        if (!cancelled) setError(String(err));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [characterSha, weaponSet, overridesKey, speculativeKey]);

  useEffect(() => {
    const container = hostRef.current;
    if (!container || !sceneData || sceneData.parts.length === 0) return;

    const minW = embedded ? 180 : 300;
    const minH = embedded ? 260 : 360;
    const width = Math.max(minW, container.clientWidth);
    const height = Math.max(minH, container.clientHeight);

    const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    renderer.setSize(width, height);
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    renderer.toneMapping = THREE.ACESFilmicToneMapping;
    renderer.toneMappingExposure = 1.0;
    container.innerHTML = "";
    container.appendChild(renderer.domElement);

    const scene = new THREE.Scene();

    const ambient = new THREE.AmbientLight(0xffffff, 0.35);
    scene.add(ambient);

    const hemi = new THREE.HemisphereLight(0xf5e8d6, 0x2b241d, 0.65);
    scene.add(hemi);

    const keyLight = new THREE.DirectionalLight(0xffedd6, 1.15);
    keyLight.position.set(2.8, 5.0, 4.5);
    scene.add(keyLight);

    const rimLight = new THREE.DirectionalLight(0x9cb9e8, 0.45);
    rimLight.position.set(-3.5, 3.2, -3.5);
    scene.add(rimLight);

    const fillLight = new THREE.DirectionalLight(0xffd6b0, 0.45);
    fillLight.position.set(-2.6, 2.0, 3.6);
    scene.add(fillLight);

    const rootGroup = new THREE.Group();
    scene.add(rootGroup);

    const loader = new THREE.TextureLoader();
    const disposables: Array<{ dispose: () => void }> = [];

    for (const part of sceneData.parts) {
      const geo = new THREE.BufferGeometry();
      geo.setAttribute("position", new THREE.Float32BufferAttribute(part.positions, 3));
      geo.setAttribute("normal", new THREE.Float32BufferAttribute(part.normals, 3));
      geo.setAttribute("uv", new THREE.Float32BufferAttribute(part.uvs, 2));
      geo.setIndex(part.indices);
      disposables.push(geo);

      let map: THREE.Texture | null = null;
      if (part.base_texture_url) {
        map = loader.load(part.base_texture_url);
        map.colorSpace = THREE.SRGBColorSpace;
        map.flipY = false;
        map.wrapS = THREE.RepeatWrapping;
        map.wrapT = THREE.RepeatWrapping;
        disposables.push(map);
      }

      let emissiveMap: THREE.Texture | null = null;
      if (part.glow_texture_url) {
        emissiveMap = loader.load(part.glow_texture_url);
        emissiveMap.colorSpace = THREE.SRGBColorSpace;
        emissiveMap.flipY = false;
        emissiveMap.wrapS = THREE.RepeatWrapping;
        emissiveMap.wrapT = THREE.RepeatWrapping;
        disposables.push(emissiveMap);
      }

      const mat = new THREE.MeshStandardMaterial({
        color: map ? 0xffffff : 0x9aa3b2,
        map,
        emissive: emissiveMap ? new THREE.Color(0xffc978) : new THREE.Color(0x000000),
        emissiveMap,
        emissiveIntensity: emissiveMap ? 1.1 : 0,
        roughness: 0.9,
        metalness: 0.05,
        transparent: false,
        side: THREE.DoubleSide,
      });
      disposables.push(mat);

      const mesh = new THREE.Mesh(geo, mat);
      const matrix = new THREE.Matrix4().fromArray(part.transform);
      mesh.applyMatrix4(matrix);
      rootGroup.add(mesh);
    }

    const box = new THREE.Box3().setFromObject(rootGroup);
    const center = new THREE.Vector3();
    const size = new THREE.Vector3();
    box.getCenter(center);
    box.getSize(size);

    rootGroup.position.set(-center.x, -box.min.y, -center.z);

    if (!embedded) {
      const pedestalGeo = new THREE.CylinderGeometry(0.9, 1.05, 0.12, 36);
      const pedestalMat = new THREE.MeshStandardMaterial({
        color: 0x1d1f26,
        roughness: 0.85,
        metalness: 0.25,
      });
      const pedestal = new THREE.Mesh(pedestalGeo, pedestalMat);
      pedestal.position.y = -0.06;
      scene.add(pedestal);
      disposables.push(pedestalGeo, pedestalMat);
    }

    const focusY = Math.max(0.6, size.y * 0.5);
    const defaultRadius = embedded
      ? Math.max(2.3, size.y * 1.58)
      : Math.max(2.4, Math.max(size.x, size.y, size.z) * 1.65);

    const camera = new THREE.PerspectiveCamera(36, width / height, 0.05, 100);
    let yaw = embedded ? 0.04 : 0.25;
    let pitch = embedded ? 0.08 : 0.14;
    let radius = defaultRadius;
    let dragging = false;
    let lastX = 0;
    let lastY = 0;

    const updateCamera = () => {
      const clampedPitch = Math.max(-0.55, Math.min(0.85, pitch));
      camera.position.set(
        Math.sin(yaw) * Math.cos(clampedPitch) * radius,
        focusY + Math.sin(clampedPitch) * radius,
        Math.cos(yaw) * Math.cos(clampedPitch) * radius,
      );
      camera.lookAt(0, focusY, 0);
    };
    updateCamera();

    resetViewRef.current = () => {
      yaw = embedded ? 0.04 : 0.25;
      pitch = embedded ? 0.08 : 0.14;
      radius = defaultRadius;
      updateCamera();
    };
    nudgeYawRef.current = (delta: number) => {
      yaw += delta;
      updateCamera();
    };

    const dom = renderer.domElement;
    const onPointerDown = (e: PointerEvent) => {
      dragging = true;
      lastX = e.clientX;
      lastY = e.clientY;
      dom.setPointerCapture(e.pointerId);
    };
    const onPointerMove = (e: PointerEvent) => {
      if (!dragging) return;
      const dx = e.clientX - lastX;
      const dy = e.clientY - lastY;
      lastX = e.clientX;
      lastY = e.clientY;
      yaw -= dx * 0.01;
      pitch += dy * 0.008;
      updateCamera();
    };
    const onPointerUp = (e: PointerEvent) => {
      dragging = false;
      if (dom.hasPointerCapture(e.pointerId)) {
        dom.releasePointerCapture(e.pointerId);
      }
    };
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      radius = Math.max(1.2, Math.min(defaultRadius * 2.4, radius + e.deltaY * 0.003));
      updateCamera();
    };

    dom.addEventListener("pointerdown", onPointerDown);
    dom.addEventListener("pointermove", onPointerMove);
    dom.addEventListener("pointerup", onPointerUp);
    dom.addEventListener("wheel", onWheel, { passive: false });

    const resizeObserver = new ResizeObserver(() => {
      const nw = Math.max(minW, container.clientWidth);
      const nh = Math.max(minH, container.clientHeight);
      camera.aspect = nw / nh;
      camera.updateProjectionMatrix();
      renderer.setSize(nw, nh);
    });
    resizeObserver.observe(container);

    let raf = 0;
    const animate = () => {
      raf = requestAnimationFrame(animate);
      if (autoRotateRef.current && !dragging) {
        yaw += 0.006;
        updateCamera();
      }
      renderer.render(scene, camera);
    };
    animate();

    return () => {
      cancelAnimationFrame(raf);
      resizeObserver.disconnect();
      dom.removeEventListener("pointerdown", onPointerDown);
      dom.removeEventListener("pointermove", onPointerMove);
      dom.removeEventListener("pointerup", onPointerUp);
      dom.removeEventListener("wheel", onWheel);
      for (const d of disposables) d.dispose();
      renderer.dispose();
    };
  }, [sceneData, embedded]);

  if (embedded) {
    return (
      <div className="gd-portrait-stage">
        {loading && (
          <div className="gd-portrait-loading">Loading 3D character…</div>
        )}
        {error && <div className="gd-portrait-loading">{error}</div>}
        <div
          ref={hostRef}
          className="gd-portrait-canvas"
          style={{ display: loading || error ? "none" : "block" }}
        />
        <div className="gd-portrait-top-controls">
          <button
            type="button"
            className="gd-mini-btn"
            title={autoRotate ? "Pause auto-rotate" : "Enable auto-rotate"}
            onClick={() => setAutoRotate((v) => !v)}
          >
            {autoRotate ? "Pause" : "Spin"}
          </button>
          <button
            type="button"
            className="gd-mini-btn"
            title="Reset camera angle"
            onClick={() => resetViewRef.current?.()}
          >
            Reset
          </button>
        </div>
        <button
          type="button"
          className="gd-rotate-arrow left"
          title="Rotate character left"
          onClick={() => nudgeYawRef.current?.(-0.45)}
        >
          ↶
        </button>
        <button
          type="button"
          className="gd-rotate-arrow right"
          title="Rotate character right"
          onClick={() => nudgeYawRef.current?.(0.45)}
        >
          ↷
        </button>
      </div>
    );
  }

  return (
    <div className="panel-card" style={{ display: "flex", flexDirection: "column", gap: 10 }}>
      <div
        style={{
          display: "flex",
          justifyContent: "space-between",
          alignItems: "center",
          gap: 8,
          flexWrap: "wrap",
        }}
      >
        <div>
          <strong style={{ color: "var(--gold)" }}>3D Character Preview</strong>
          <span style={{ fontSize: 12, color: "var(--text-muted)", marginLeft: 8 }}>
            Drag to rotate · Scroll to zoom
          </span>
        </div>
        <div className="btn-row">
          <button
            type="button"
            style={{ padding: "3px 10px", fontSize: 12 }}
            onClick={() => setAutoRotate((v) => !v)}
          >
            {autoRotate ? "Pause Spin" : "Auto-Spin"}
          </button>
          <button
            type="button"
            style={{ padding: "3px 10px", fontSize: 12 }}
            onClick={() => resetViewRef.current?.()}
          >
            Reset View
          </button>
        </div>
      </div>

      {loading && (
        <div style={{ padding: 24, textAlign: "center", color: "var(--text-muted)" }}>
          Loading 3D meshes &amp; textures from local Grim Dawn archives…
        </div>
      )}
      {error && <div className="banner error">{error}</div>}

      <div
        ref={hostRef}
        style={{
          width: "100%",
          height: 410,
          borderRadius: 8,
          background: "radial-gradient(circle at 50% 42%, #232734 0%, #0d0f14 100%)",
          border: "1px solid var(--border)",
          cursor: "grab",
          display: loading || error ? "none" : "block",
        }}
      />
    </div>
  );
}
