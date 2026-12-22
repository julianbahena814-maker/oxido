// Fondo del tema PLANETA: compute shader WGSL real con wgpu
// (Vulkan en Linux, DX12 en Windows, Metal en macOS). Se renderiza a
// media resolucion (640x360) y se escala al buffer 1280x720 de minifb;
// la interfaz (tarjetas, textos) se sigue dibujando en CPU encima.
// El render corre en un hilo aparte: la interfaz nunca espera a la
// GPU ni a la descarga del frame, asi el carrusel no se traba.
// Si no hay GPU compatible, dibujar() devuelve false y el tema usa el
// fondo procedural de CPU: la app nunca se cae por esto.
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::Duration;

pub const ANCHO_GPU: u32 = 640;
pub const ALTO_GPU: u32 = 360;

const SHADER: &str = r#"
struct Uniformes {
    tiempo: f32,
    ancho: f32,
    alto: f32,
    relleno: f32,
}
@group(0) @binding(0) var<uniform> u: Uniformes;
@group(0) @binding(1) var<storage, read_write> pixeles: array<u32>;

fn hash(p: vec2<f32>) -> f32 {
    // Hash sin seno: mucho mas barato en GPU integrada, mismo aspecto
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, vec3<f32>(p3.y, p3.z, p3.x) + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}
fn ruido(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), s.x),
        mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), s.x),
        s.y);
}
fn fbm(p0: vec2<f32>) -> f32 {
    var p = p0;
    var valor = 0.0;
    var amplitud = 0.55;
    for (var i = 0; i < 4; i++) {
        valor += amplitud * ruido(p);
        p = p * 2.03 + vec2<f32>(17.3, 9.1);
        amplitud *= 0.52;
    }
    return valor;
}
fn paleta(t: f32) -> vec3<f32> {
    // Nebulosa Oxido: azul profundo -> turquesa -> violeta -> cobre
    let c1 = vec3<f32>(0.012, 0.030, 0.075);
    let c2 = vec3<f32>(0.000, 0.420, 0.480);
    let c3 = vec3<f32>(0.360, 0.120, 0.650);
    let c4 = vec3<f32>(1.000, 0.450, 0.090);
    var color = mix(c1, c2, smoothstep(0.05, 0.48, t));
    color = mix(color, c3, smoothstep(0.45, 0.75, t));
    color = mix(color, c4, smoothstep(0.78, 1.05, t));
    return color;
}


fn rotar(p: vec2<f32>, a: f32) -> vec2<f32> {
    let c = cos(a); let s = sin(a);
    return vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y);
}
fn sdf_escena(p0: vec3<f32>, tiempo: f32) -> vec2<f32> {
    // x = distancia, y = material (0 planeta, 1 anillo)
    var p = p0;
    let pxz = rotar(p.xz, tiempo * 0.18); p = vec3<f32>(pxz.x, p.y, pxz.y);
    let planeta = length(p) - 0.62;
    var q = p;
    let qyz = rotar(q.yz, 0.42); q = vec3<f32>(q.x, qyz.x, qyz.y);
    let anillo = length(vec2<f32>(length(q.xz) - 1.05, q.y)) - 0.055;
    if (planeta < anillo) { return vec2<f32>(planeta, 0.0); }
    return vec2<f32>(anillo, 1.0);
}
fn normal_escena(p: vec3<f32>, tiempo: f32) -> vec3<f32> {
    let e = 0.0015;
    let d = sdf_escena(p, tiempo).x;
    return normalize(vec3<f32>(
        sdf_escena(p + vec3<f32>(e, 0.0, 0.0), tiempo).x - d,
        sdf_escena(p + vec3<f32>(0.0, e, 0.0), tiempo).x - d,
        sdf_escena(p + vec3<f32>(0.0, 0.0, e), tiempo).x - d));
}

@compute @workgroup_size(16, 16)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= u32(u.ancho) || id.y >= u32(u.alto)) { return; }
    let uv = vec2<f32>(f32(id.x) / u.ancho, f32(id.y) / u.alto);
    let aspecto = u.ancho / u.alto;
    var p = vec2<f32>(uv.x * aspecto, uv.y) * 3.2;
    let t = u.tiempo * 0.055;

    // Textura procedural con deformacion de dominio (domain warping)
    let q = vec2<f32>(fbm(p + vec2<f32>(t, -t * 0.7)),
                      fbm(p + vec2<f32>(5.2 - t * 0.6, 1.3 + t)));
    let r = vec2<f32>(fbm(p + 2.6 * q + vec2<f32>(1.7 + t * 0.8, 9.2)),
                      fbm(p + 2.6 * q + vec2<f32>(8.3, 2.8 - t * 0.5)));
    let nebulosa = fbm(p + 2.8 * r);
    var color = paleta(nebulosa * 0.88 + length(q) * 0.16);

    // Aurora: bandas de luz onduladas arriba
    let onda = sin((uv.x * 5.0 + u.tiempo * 0.35) + q.x * 6.0) * 0.06;
    let banda = exp(-pow((uv.y - 0.20 - onda) * 7.0, 2.0));
    color += vec3<f32>(0.05, 0.85, 0.55) * banda * 0.35;
    let banda2 = exp(-pow((uv.y - 0.30 - onda * 1.4) * 9.0, 2.0));
    color += vec3<f32>(0.55, 0.20, 0.95) * banda2 * 0.22;

    // PLANETA CLASICO (relleno = 1): planeta cobre 2D con anillo, tal
    // como era el primer tema GPU antes del raymarching.
    if (u.relleno > 0.5) {
        let centro = vec2<f32>(0.80 * aspecto, 0.24);
        let pp = vec2<f32>(uv.x * aspecto, uv.y);
        let dist = length(pp - centro);
        let planeta = smoothstep(0.105, 0.098, dist);
        let luz = clamp(0.55 + (centro.x - pp.x) * 4.0, 0.12, 1.0);
        color = mix(color, vec3<f32>(0.95, 0.42, 0.10) * luz, planeta * 0.92);
        let anillo_y = (pp.y - centro.y) * 3.4;
        let anillo = exp(-pow((length(vec2<f32>(pp.x - centro.x, anillo_y)) - 0.175) * 42.0, 2.0));
        color += vec3<f32>(1.0, 0.62, 0.25) * anillo * (1.0 - planeta) * 0.75;
    } else
    // Planeta 3D real: raymarching SDF con luz, fresnel y un rebote
    // de reflexion hacia la nebulosa (ray tracing de un bounce).
    // Solo se marcha en la zona del planeta para no gastar GPU.
    if (uv.x > 0.52 && uv.y < 0.62) {
        let centro_pantalla = vec2<f32>(0.79, 0.26);
        let ndc = vec2<f32>((uv.x - centro_pantalla.x) * aspecto,
                            centro_pantalla.y - uv.y) * 2.6;
        let origen = vec3<f32>(0.0, 0.15, 3.4);
        let direccion = normalize(vec3<f32>(ndc, -1.9));
        var distancia = 0.0;
        var material = -1.0;
        var punto = origen;
        for (var paso = 0; paso < 42; paso++) {
            punto = origen + direccion * distancia;
            let golpe = sdf_escena(punto, u.tiempo);
            if (golpe.x < 0.002) { material = golpe.y; break; }
            distancia += golpe.x * 0.92;
            if (distancia > 7.0) { break; }
        }
        if (material >= 0.0) {
            let normal = normal_escena(punto, u.tiempo);
            let luz_dir = normalize(vec3<f32>(-0.65, 0.55, 0.75));
            let difusa = clamp(dot(normal, luz_dir), 0.0, 1.0);
            let vista = normalize(origen - punto);
            let fresnel = pow(1.0 - clamp(dot(normal, vista), 0.0, 1.0), 3.0);
            let especular = pow(clamp(dot(reflect(-luz_dir, normal), vista), 0.0, 1.0), 42.0);
            var base = vec3<f32>(0.92, 0.40, 0.10);
            if (material > 0.5) { base = vec3<f32>(1.0, 0.72, 0.34); }
            // Textura procedural sobre la superficie 3D
            let textura = ruido(punto.xy * 4.0 + punto.z * 2.0) * 0.65
                + ruido(punto.xy * 9.0 - punto.z * 3.0) * 0.35;
            base *= 0.72 + textura * 0.55;
            var sombreado = base * (0.10 + difusa * 0.95)
                + vec3<f32>(1.0, 0.85, 0.65) * especular * 0.85
                + vec3<f32>(0.10, 0.85, 0.80) * fresnel * 0.55;
            // Rebote: el rayo reflejado muestrea la nebulosa
            let reflejo_dir = reflect(-vista, normal);
            let reflejo = paleta(ruido(reflejo_dir.xy * 2.4 + u.tiempo * 0.03) * 1.1);
            sombreado += reflejo * (0.16 + fresnel * 0.55);
            color = sombreado;
        }
        // Bloom suave alrededor del planeta
        let halo = exp(-length(ndc) * 2.1);
        color += vec3<f32>(1.0, 0.45, 0.12) * halo * 0.16;
    }

    // Particulas: 3 capas de polvo estelar en movimiento (solo GPU nuevo)
    if (u.relleno < 0.5) {
    for (var capa = 0; capa < 3; capa++) {
        let escala = 42.0 + f32(capa) * 38.0;
        let velocidad = 0.012 + f32(capa) * 0.010;
        let puv = uv * vec2<f32>(escala * aspecto, escala)
            + vec2<f32>(u.tiempo * velocidad * escala, -u.tiempo * velocidad * escala * 0.4);
        let celda_p = floor(puv);
        let centro_p = vec2<f32>(hash(celda_p + f32(capa) * 31.0),
                                 hash(celda_p + f32(capa) * 57.0));
        let d_particula = length(fract(puv) - centro_p);
        let brillo = smoothstep(0.09, 0.0, d_particula)
            * step(0.86, hash(celda_p + 91.0));
        color += vec3<f32>(0.75, 0.95, 1.0) * brillo * (0.25 + f32(capa) * 0.22);
    }
    }

    // Estrellas con parpadeo
    let celda = floor(uv * vec2<f32>(180.0, 100.0));
    let estrella = step(0.996, hash(celda));
    let parpadeo = 0.55 + 0.45 * sin(u.tiempo * 3.0 + hash(celda + 7.0) * 40.0);
    color += vec3<f32>(0.9, 0.95, 1.0) * estrella * parpadeo * smoothstep(0.85, 0.35, uv.y);

    // Piso rejilla en perspectiva con brillo cobre/turquesa
    if (uv.y > 0.76) {
        let profundidad = (uv.y - 0.76) / 0.24;
        let gx = abs(fract((uv.x - 0.5) * (6.0 + profundidad * 26.0)) - 0.5);
        let gy = abs(fract(pow(profundidad, 1.6) * 9.0 - u.tiempo * 0.35) - 0.5);
        let linea = smoothstep(0.46, 0.5, max(gx, gy));
        color += mix(vec3<f32>(0.0, 0.7, 0.8), vec3<f32>(1.0, 0.45, 0.1), uv.x)
            * linea * profundidad * 0.55;
        color *= 0.55 + profundidad * 0.45;
    }

    // Vineta + grano de pelicula
    let vineta = smoothstep(1.25, 0.45, length(uv - vec2<f32>(0.5, 0.48)));
    color *= 0.30 + 0.42 * vineta;
    color += (hash(uv * 913.0 + fract(u.tiempo) * 17.0) - 0.5) * 0.035;

    // Postproceso: aberracion cromatica radial + contraste filmico
    // (solo GPU nuevo; el original no lo tenia)
    if (u.relleno < 0.5) {
        let radio = length(uv - vec2<f32>(0.5));
        color.r *= 1.0 + radio * 0.16;
        color.b *= 1.0 + radio * 0.22;
        color = color * color * (3.0 - 2.0 * color);
    }
    let rgb = clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0;
    pixeles[id.y * u32(u.ancho) + id.x] =
        (u32(rgb.r) << 16u) | (u32(rgb.g) << 8u) | u32(rgb.b);
}
"#;

struct FondoGpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    bind_group: wgpu::BindGroup,
    uniforme: wgpu::Buffer,
    salida: wgpu::Buffer,
    descarga: wgpu::Buffer,
    ultimo: Vec<u32>,
}


fn crear() -> Option<FondoGpu> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false, apply_limit_buckets: false,
    }))
    .ok()?;
    let info = adapter.get_info();
    let nombre = format!("{} ({:?})", info.name, info.backend);
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("oxido-gpu-shaders"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::downlevel_defaults(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        trace: wgpu::Trace::Off,
    }))
    .ok()?;
    let ambito_error = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let modulo = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("fondo-oxido"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let uniforme = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 16,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bytes = (ANCHO_GPU * ALTO_GPU * 4) as u64;
    let salida = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: bytes,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let descarga = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: bytes,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    min_binding_size: std::num::NonZeroU64::new(16),
                    has_dynamic_offset: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    min_binding_size: std::num::NonZeroU64::new(4),
                    has_dynamic_offset: false,
                },
                count: None,
            },
        ],
    });
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: uniforme.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: salida.as_entire_binding() },
        ],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: Some(&pipeline_layout),
        module: &modulo,
        entry_point: Some("main"),
        compilation_options: wgpu::PipelineCompilationOptions::default(),
        cache: None,
    });
    if pollster::block_on(ambito_error.pop()).is_some() { println!("GPU shaders: shader invalido, fondo CPU"); return None; }
    println!("GPU shaders wgpu: {nombre}");
    Some(FondoGpu {
        device,
        queue,
        pipeline,
        bind_group,
        uniforme,
        salida,
        descarga,
        ultimo: vec![0; (ANCHO_GPU * ALTO_GPU) as usize],
    })
}

impl FondoGpu {
    fn renderizar(&mut self, tiempo: f32, clasico: bool) {
        let mut datos = [0u8; 16];
        datos[0..4].copy_from_slice(&tiempo.to_le_bytes());
        datos[4..8].copy_from_slice(&(ANCHO_GPU as f32).to_le_bytes());
        datos[8..12].copy_from_slice(&(ALTO_GPU as f32).to_le_bytes());
        datos[12..16].copy_from_slice(&(if clasico { 1.0f32 } else { 0.0 }).to_le_bytes());
        self.queue.write_buffer(&self.uniforme, 0, &datos);
        let mut encoder =
            self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: None,
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.dispatch_workgroups(ANCHO_GPU / 16, ALTO_GPU / 16, 1);
        }
        encoder.copy_buffer_to_buffer(&self.salida, 0, &self.descarga, 0, self.salida.size());
        self.queue.submit([encoder.finish()]);
        let slice = self.descarga.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        if self.device.poll(wgpu::PollType::wait_indefinitely()).is_err() {
            return;
        }
        if let Ok(mapeado) = slice.get_mapped_range() {
            for (dst, trozo) in self.ultimo.iter_mut().zip(mapeado.chunks_exact(4)) {
                *dst = u32::from_le_bytes([trozo[0], trozo[1], trozo[2], trozo[3]]);
            }
        }
        self.descarga.unmap();
    }
}

// Estado compartido entre la interfaz y el hilo que renderiza.
struct Compartido {
    pedido: Mutex<(f32, bool)>, // (tiempo, clasico) que pide la UI
    ultimo: RwLock<Option<Vec<u32>>>, // frame GPU mas reciente
    fallido: Mutex<bool>,       // sin GPU usable: fondo CPU
}

static COMPARTIDO: OnceLock<Compartido> = OnceLock::new();
static HILO: OnceLock<()> = OnceLock::new();

fn compartido() -> &'static Compartido {
    COMPARTIDO.get_or_init(|| Compartido {
        pedido: Mutex::new((0.0, false)),
        ultimo: RwLock::new(None),
        fallido: Mutex::new(false),
    })
}

// Hilo de fondo: renderiza a 30 fps maximo y solo cuando la UI pide
// un tiempo nuevo (si el tema no esta en pantalla, no gasta GPU).
// La espera de la GPU y la descarga del frame pasan aqui, nunca en
// el hilo de la interfaz.
fn hilo_gpu() {
    let Some(mut gpu) = crear() else {
        *compartido().fallido.lock().unwrap() = true;
        return;
    };
    let mut ultimo_tiempo = f32::NEG_INFINITY;
    let mut ultimo_clasico: Option<bool> = None;
    loop {
        let (tiempo, clasico) = *compartido().pedido.lock().unwrap();
        let toca = ultimo_clasico != Some(clasico)
            || tiempo < ultimo_tiempo
            || tiempo - ultimo_tiempo >= 1.0 / 30.0;
        if !toca {
            std::thread::sleep(Duration::from_millis(4));
            continue;
        }
        gpu.renderizar(tiempo, clasico);
        ultimo_tiempo = tiempo;
        ultimo_clasico = Some(clasico);
        // Publicar sin copiar: se intercambia el frame nuevo por el
        // viejo, que se reusa como buffer del siguiente render.
        let mut guardia = compartido().ultimo.write().unwrap();
        match &mut *guardia {
            Some(frame) => std::mem::swap(&mut gpu.ultimo, frame),
            None => {
                *guardia = Some(std::mem::take(&mut gpu.ultimo));
                gpu.ultimo = vec![0; (ANCHO_GPU * ALTO_GPU) as usize];
            }
        }
    }
}

/// Dibuja el fondo shader en el buffer 1280x720 usando el frame mas
/// reciente del hilo GPU. Devuelve false si aun no hay frame o no hay
/// GPU usable (el llamador pone el fondo de CPU). Nunca bloquea.
pub fn dibujar(buffer: &mut [u32], ancho: usize, alto: usize, tiempo: f32, clasico: bool) -> bool {
    let comp = compartido();
    if *comp.fallido.lock().unwrap() {
        return false;
    }
    *comp.pedido.lock().unwrap() = (tiempo, clasico);
    HILO.get_or_init(|| {
        std::thread::spawn(hilo_gpu);
    });
    let guardia = comp.ultimo.read().unwrap();
    let Some(frame) = &*guardia else { return false };
    let (gw, gh) = (ANCHO_GPU as usize, ALTO_GPU as usize);
    if ancho == gw * 2 && alto == gh * 2 && buffer.len() >= ancho * alto {
        // Escalado x2 exacto sin divisiones: cada pixel se duplica y
        // cada fila se copia a la siguiente.
        for sy in 0..gh {
            let src = &frame[sy * gw..(sy + 1) * gw];
            let (fila0, fila1) = buffer[sy * 2 * ancho..(sy * 2 + 2) * ancho]
                .split_at_mut(ancho);
            for (dst, &px) in fila0.chunks_exact_mut(2).zip(src) {
                dst[0] = px;
                dst[1] = px;
            }
            fila1.copy_from_slice(fila0);
        }
    } else {
        for y in 0..alto {
            let sy = y * gh / alto.max(1);
            for x in 0..ancho {
                buffer[y * ancho + x] = frame[sy * gw + x * gw / ancho.max(1)];
            }
        }
    }
    true
}
