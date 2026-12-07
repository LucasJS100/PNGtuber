# Exporta a cena (filhos de `root`) para o formato binário OP3D lido pelo app em Rust.
# Cada objeto pode ter o atributo "part" (nome da peça animável); sem ele vai para "base".
import bpy, struct, math, mathutils

QS = 0.25  # posições quantizadas em ±QS metros (i16)


def mat_record(m):
    nt = m.node_tree
    if m.name.startswith("mao"):
        bs = nt.nodes.get("Principled BSDF")
        base = tuple(bs.inputs["Base Color"].default_value[:3])
        emc = tuple(bs.inputs["Emission Color"].default_value[:3])
        mr = [n for n in nt.nodes if n.type == "MAP_RANGE"][0]
        return 2, base, emc, mr.inputs["To Min"].default_value, mr.inputs["To Max"].default_value, 0.6
    em = [n for n in nt.nodes if n.type == "EMISSION"]
    if em and not [n for n in nt.nodes if n.type == "BSDF_PRINCIPLED"]:
        e = em[0]
        return 1, (0, 0, 0), tuple(e.inputs["Color"].default_value[:3]), e.inputs["Strength"].default_value, 0.0, 0.5
    p = [n for n in nt.nodes if n.type == "BSDF_PRINCIPLED"][0]
    try:
        spec = p.inputs["Specular IOR Level"].default_value
    except KeyError:
        spec = 0.5
    return 0, tuple(p.inputs["Base Color"].default_value[:3]), (0, 0, 0), spec, 0.0, p.inputs["Roughness"].default_value


def s8(b, s):
    e = s.encode("utf-8")
    b += struct.pack("<B", len(e)) + e


def export(root, path, lit_map, anchors):
    dg = bpy.context.evaluated_depsgraph_get()
    inv = root.matrix_world.inverted()
    mats, mat_ix = [], {}
    parts = {}  # nome -> (verts dict, lista de vértices, índices)

    def mid(m):
        if m.name not in mat_ix:
            mat_ix[m.name] = len(mats)
            mats.append(m)
        return mat_ix[m.name]

    objs = [o for o in bpy.data.objects if o.type in ("MESH", "CURVE", "FONT", "META") and (o.parent == root or o.get("part"))]
    seen_meta = False
    for o in objs:
        if o.type == "META":
            # metaballs da mesma "família" viram uma malha só no objeto base
            if not o.get("part"):
                continue
        oe = o.evaluated_get(dg)
        me = oe.to_mesh()
        if me is None or len(me.polygons) == 0:
            oe.to_mesh_clear()
            continue
        me.calc_loop_triangles()
        try:
            me.calc_normals_split()
            ln = [l.normal.copy() for l in me.loops]
        except Exception:
            ln = [cn.vector.copy() for cn in me.corner_normals]
        mw = inv @ o.matrix_world
        nm = mw.to_3x3().inverted().transposed()
        pname = o.get("part", "base")
        verts, vlist, idx = parts.setdefault(pname, ({}, [], []))
        slots = [s.material for s in o.material_slots]
        for t in me.loop_triangles:
            m = slots[t.material_index] if t.material_index < len(slots) and slots[t.material_index] else None
            if m is None:
                continue
            mi = mid(m)
            tri = []
            for li in t.loops:
                v = me.loops[li].vertex_index
                p = mw @ me.vertices[v].co
                n = (nm @ ln[li]).normalized()
                q = tuple(max(-32767, min(32767, round(c / QS * 32767))) for c in p)
                qn = tuple(max(-127, min(127, round(c * 127))) for c in n)
                key = (q, qn, mi)
                if key not in verts:
                    verts[key] = len(vlist)
                    vlist.append(key)
                tri.append(verts[key])
            if tri[0] != tri[1] and tri[1] != tri[2] and tri[0] != tri[2]:
                idx.extend(tri)
        oe.to_mesh_clear()
    # variantes "aceso" precisam existir na tabela
    for a, b in list(lit_map.items()):
        if a in bpy.data.materials and b in bpy.data.materials:
            mid(bpy.data.materials[b])
    b = bytearray(b"OP3D") + struct.pack("<If", 1, QS)
    b += struct.pack("<I", len(mats))
    for m in mats:
        kind, base, emc, s1, s2, rough = mat_record(m)
        s8(b, m.name)
        lit = mat_ix.get(lit_map.get(m.name, ""), -1)
        b += struct.pack("<B3f3f3fh", kind, *base, *emc, s1, s2, rough, lit)
    b += struct.pack("<I", len(anchors))
    for k, v in anchors.items():
        s8(b, k)
        b += struct.pack("<3f", *v)
    b += struct.pack("<I", len(parts))
    tv = ti = 0
    for name, (verts, vlist, idx) in parts.items():
        s8(b, name)
        b += struct.pack("<II", len(vlist), len(idx))
        for q, qn, mi in vlist:
            b += struct.pack("<3h3bB", *q, *qn, mi)
        fmt = "<%dH" % len(idx) if len(vlist) < 65536 else "<%dI" % len(idx)
        b += struct.pack(fmt, *idx)
        tv += len(vlist); ti += len(idx) // 3
    open(path, "wb").write(b)
    print("EXPORT", path, "parts", len(parts), "verts", tv, "tris", ti, "bytes", len(b), "mats", [m.name for m in mats])
