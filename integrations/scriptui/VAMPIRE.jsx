// VAMPIRE VFX Suite — Dockable ScriptUI Panel for EffectCraft (Window > VAMPIRE.jsx)
// Auto-synced from Project VAMPIRE (54 effects, 10 editable presets).
// Uses only official EffectCraft / ExtendScript DOM APIs; preserves all existing plugins & projects.

(function vampirePanel(thisObj) {
  var EFFECTS = [
  {
    "id": "com.vampire.vfx.light.advanced_glow",
    "name": "VAMPIRE Advanced Glow",
    "category": "VAMPIRE Light & Glow",
    "description": "Multi-scale HDR luminance glow with independent XY anamorphic stretch and chromatic RGB falloff.",
    "pointParams": [],
    "popupParams": [
      "blend_mode",
      "show"
    ]
  },
  {
    "id": "com.vampire.vfx.light.cinematic_bloom",
    "name": "VAMPIRE Cinematic Bloom",
    "category": "VAMPIRE Light & Glow",
    "description": "Silky cascaded HDR optical bloom with filmic soft knee, warmth color shift, and optional anamorphic stretch.",
    "pointParams": [],
    "popupParams": []
  },
  {
    "id": "com.vampire.vfx.light.neon_glow",
    "name": "VAMPIRE Neon Glow",
    "category": "VAMPIRE Light & Glow",
    "description": "Dual-stage electric neon tube glow combining Sobel edge accentuation with two-tone inner/outer color bloom.",
    "pointParams": [],
    "popupParams": [
      "blend_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.light.light_rays",
    "name": "VAMPIRE Light Rays",
    "category": "VAMPIRE Light & Glow",
    "description": "Volumetric radial crepuscular light shafts streaming outward from bright highlights relative to a movable ray center.",
    "pointParams": [
      "center"
    ],
    "popupParams": [
      "blend_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.light.light_leaks",
    "name": "VAMPIRE Light Leaks",
    "category": "VAMPIRE Light & Glow",
    "description": "Organic camera-gate film light leak synthesis with dual chromatic clouds and smooth drifting animation.",
    "pointParams": [],
    "popupParams": [
      "blend_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.light.lens_flare",
    "name": "VAMPIRE Lens Flare",
    "category": "VAMPIRE Light & Glow",
    "description": "Procedural multi-element optical lens flare with core starburst, anamorphic streak, diffraction halo, and crisp hexagonal aperture ghosts.",
    "pointParams": [
      "position",
      "pivot"
    ],
    "popupParams": [
      "blend_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.light.streaks",
    "name": "VAMPIRE Streaks",
    "category": "VAMPIRE Light & Glow",
    "description": "Anamorphic directional highlight streaks with arbitrary angle and subtle chromatic fringe dispersion.",
    "pointParams": [],
    "popupParams": [
      "blend_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.light.glare",
    "name": "VAMPIRE Glare",
    "category": "VAMPIRE Light & Glow",
    "description": "Diffraction rainbow halos and multi-point specular spikes generated around overbright highlights.",
    "pointParams": [],
    "popupParams": [
      "blend_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.light.starburst",
    "name": "VAMPIRE Starburst",
    "category": "VAMPIRE Light & Glow",
    "description": "Razor-sharp multi-point specular diffraction spikes around bright highlights.",
    "pointParams": [],
    "popupParams": [
      "blend_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.light.soft_light",
    "name": "VAMPIRE Soft Light",
    "category": "VAMPIRE Light & Glow",
    "description": "Silky mist-filter soft focus and subtle filmic halation wrap preserving dark contrast.",
    "pointParams": [],
    "popupParams": []
  },
  {
    "id": "com.vampire.vfx.blur.gaussian_blur",
    "name": "VAMPIRE Gaussian Blur",
    "category": "VAMPIRE Blur & Focus",
    "description": "Resolution-independent separable Gaussian blur with linear-light highlight preservation and directional XY control.",
    "pointParams": [],
    "popupParams": [
      "quality",
      "edge_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.blur.directional_blur",
    "name": "VAMPIRE Directional Blur",
    "category": "VAMPIRE Blur & Focus",
    "description": "Oriented linear motion-streak blur along any angle with Gaussian tap weighting.",
    "pointParams": [],
    "popupParams": [
      "edge_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.blur.radial_blur",
    "name": "VAMPIRE Radial Blur",
    "category": "VAMPIRE Blur & Focus",
    "description": "Concentric rotational spin blur around an adjustable center pivot with smooth inner radius protection.",
    "pointParams": [
      "center"
    ],
    "popupParams": [
      "edge_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.blur.zoom_blur",
    "name": "VAMPIRE Zoom Blur",
    "category": "VAMPIRE Blur & Focus",
    "description": "Perspective radial zoom blur radiating from any focal center with optional bright-highlight weighting.",
    "pointParams": [
      "center"
    ],
    "popupParams": [
      "edge_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.blur.motion_blur",
    "name": "VAMPIRE Motion Blur",
    "category": "VAMPIRE Blur & Focus",
    "description": "Shutter-angle optical motion blur combining ABI 2 temporal neighbor frames (prev/next) with local gradient-flow directional blurring.",
    "pointParams": [],
    "popupParams": []
  },
  {
    "id": "com.vampire.vfx.blur.defocus",
    "name": "VAMPIRE Defocus",
    "category": "VAMPIRE Blur & Focus",
    "description": "Circle-of-confusion optical lens defocus preserving crisp bright-spot disks rather than Gaussian smoothing.",
    "pointParams": [],
    "popupParams": [
      "edge_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.blur.bokeh",
    "name": "VAMPIRE Bokeh",
    "category": "VAMPIRE Blur & Focus",
    "description": "Polygonal cinema-lens aperture bokeh with configurable blade count, curvature, rotation, and specular bloom.",
    "pointParams": [],
    "popupParams": [
      "edge_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.blur.lens_blur",
    "name": "VAMPIRE Lens Blur",
    "category": "VAMPIRE Blur & Focus",
    "description": "Physically motivated camera lens blur with iris geometry, specular highlight bloom, and subtle longitudinal chromatic fringing.",
    "pointParams": [],
    "popupParams": [
      "edge_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.blur.selective_focus",
    "name": "VAMPIRE Selective Focus",
    "category": "VAMPIRE Blur & Focus",
    "description": "Tilt-shift miniature band or radial elliptical rack-focus with smooth depth falloff.",
    "pointParams": [
      "center"
    ],
    "popupParams": [
      "mode"
    ]
  },
  {
    "id": "com.vampire.vfx.distort.lens_distortion",
    "name": "VAMPIRE Lens Distortion",
    "category": "VAMPIRE Distortion",
    "description": "Brown-Conrady barrel and pincushion optical lens warp with zoom compensation and subtle chromatic edge dispersion.",
    "pointParams": [
      "center"
    ],
    "popupParams": [
      "edge_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.distort.wave_distortion",
    "name": "VAMPIRE Wave Distortion",
    "category": "VAMPIRE Distortion",
    "description": "Harmonic traveling sine/triangle spatial wave displacement with arbitrary orientation and independent XY amplitude.",
    "pointParams": [],
    "popupParams": [
      "wave_type",
      "edge_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.distort.turbulence",
    "name": "VAMPIRE Turbulence",
    "category": "VAMPIRE Distortion",
    "description": "Organic multi-octave FBM curl fluid turbulence displacement.",
    "pointParams": [],
    "popupParams": [
      "edge_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.distort.heat_haze",
    "name": "VAMPIRE Heat Haze",
    "category": "VAMPIRE Distortion",
    "description": "Rising atmospheric thermal refraction shimmer with optional vertical horizon falloff and shimmer softness.",
    "pointParams": [],
    "popupParams": []
  },
  {
    "id": "com.vampire.vfx.distort.ripple",
    "name": "VAMPIRE Ripple",
    "category": "VAMPIRE Distortion",
    "description": "Concentric damped radial wave ripples emanating outward from any center point.",
    "pointParams": [
      "center"
    ],
    "popupParams": [
      "edge_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.distort.displacement",
    "name": "VAMPIRE Displacement",
    "category": "VAMPIRE Distortion",
    "description": "Refractive optical displacement driven by self luminance gradients, RGB channel offsets, or procedural frosted-glass maps.",
    "pointParams": [],
    "popupParams": [
      "map_source",
      "edge_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.distort.chromatic_aberration",
    "name": "VAMPIRE Chromatic Aberration",
    "category": "VAMPIRE Distortion",
    "description": "Multi-sample spectral R/G/B lens dispersion with radial edge falloff and lateral prism offset.",
    "pointParams": [
      "center"
    ],
    "popupParams": [
      "edge_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.distort.fisheye",
    "name": "VAMPIRE Fisheye",
    "category": "VAMPIRE Distortion",
    "description": "Wide-angle spherical fisheye optical lens mapping with optional edge chromatic dispersion.",
    "pointParams": [
      "center"
    ],
    "popupParams": [
      "edge_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.distort.pixel_distortion",
    "name": "VAMPIRE Pixel Distortion",
    "category": "VAMPIRE Distortion",
    "description": "Quantized digital mosaic pixelation combined with deterministic per-tile scramble displacement.",
    "pointParams": [],
    "popupParams": [
      "edge_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.stylize.film_grain",
    "name": "VAMPIRE Film Grain",
    "category": "VAMPIRE Stylization",
    "description": "Luminance-weighted organic film emulsion grain with independent shadow/highlight response and grain clump sizing.",
    "pointParams": [],
    "popupParams": []
  },
  {
    "id": "com.vampire.vfx.stylize.vhs",
    "name": "VAMPIRE VHS",
    "category": "VAMPIRE Stylization",
    "description": "Analog magnetic tape emulation featuring YIQ horizontal chroma smear, tracking jitter, bottom head-switching distortion, and dropout snow.",
    "pointParams": [],
    "popupParams": []
  },
  {
    "id": "com.vampire.vfx.stylize.rgb_split",
    "name": "VAMPIRE RGB Split",
    "category": "VAMPIRE Stylization",
    "description": "Directional per-channel R/G/B offset separation for energetic stylized splits.",
    "pointParams": [],
    "popupParams": [
      "edge_mode"
    ]
  },
  {
    "id": "com.vampire.vfx.stylize.glitch",
    "name": "VAMPIRE Glitch",
    "category": "VAMPIRE Stylization",
    "description": "Digital signal glitch with horizontal scanline tears, macroblock displacement, RGB channel split, color bit-crush, and temporal stutter.",
    "pointParams": [],
    "popupParams": []
  },
  {
    "id": "com.vampire.vfx.stylize.scanlines",
    "name": "VAMPIRE Scanlines",
    "category": "VAMPIRE Stylization",
    "description": "CRT beam scanline modulation with RGB subpixel phosphor aperture grille and subtle refresh flicker.",
    "pointParams": [],
    "popupParams": []
  },
  {
    "id": "com.vampire.vfx.stylize.halftone",
    "name": "VAMPIRE Halftone",
    "category": "VAMPIRE Stylization",
    "description": "Anti-aliased rotated CMYK, RGB, Monochrome, and Duotone print halftone dot screen.",
    "pointParams": [],
    "popupParams": [
      "mode"
    ]
  },
  {
    "id": "com.vampire.vfx.stylize.posterization",
    "name": "VAMPIRE Posterization",
    "category": "VAMPIRE Stylization",
    "description": "Clean perceptual luminance or RGB band quantization with optional smooth band edges and color tinting.",
    "pointParams": [],
    "popupParams": [
      "mode"
    ]
  },
  {
    "id": "com.vampire.vfx.stylize.edge_detection",
    "name": "VAMPIRE Edge Detection",
    "category": "VAMPIRE Stylization",
    "description": "Sobel directional gradient edge detector supporting neon edges, source-colored edges, and ink overlay modes.",
    "pointParams": [],
    "popupParams": [
      "mode"
    ]
  },
  {
    "id": "com.vampire.vfx.stylize.sketch",
    "name": "VAMPIRE Sketch",
    "category": "VAMPIRE Stylization",
    "description": "Hand-drawn ink contour & cross-hatch pencil sketch renderer with adjustable paper tone and color wash.",
    "pointParams": [],
    "popupParams": []
  },
  {
    "id": "com.vampire.vfx.stylize.cartoon",
    "name": "VAMPIRE Cartoon",
    "category": "VAMPIRE Stylization",
    "description": "Cel-shaded illustration look combining smoothed flat color regions, luminance quantization, saturation boost, and inked contours.",
    "pointParams": [],
    "popupParams": []
  },
  {
    "id": "com.vampire.vfx.cinematic.film_damage",
    "name": "VAMPIRE Film Damage",
    "category": "VAMPIRE Cinematic",
    "description": "Celluloid print damage with vertical emulsion scratches, dust specks, hairs, projector gate weave, brightness flicker, and warm stock fade.",
    "pointParams": [],
    "popupParams": []
  },
  {
    "id": "com.vampire.vfx.cinematic.dust_and_scratches",
    "name": "VAMPIRE Dust and Scratches",
    "category": "VAMPIRE Cinematic",
    "description": "Impulse dust and scratch cleanup using adaptive neighborhood median replacement.",
    "pointParams": [],
    "popupParams": []
  },
  {
    "id": "com.vampire.vfx.cinematic.light_flicker",
    "name": "VAMPIRE Light Flicker",
    "category": "VAMPIRE Cinematic",
    "description": "Time-varying exposure and color temperature flicker simulating firelight, fluorescent tubes, and camera strobes.",
    "pointParams": [],
    "popupParams": [
      "waveform"
    ]
  },
  {
    "id": "com.vampire.vfx.cinematic.vignette",
    "name": "VAMPIRE Cinematic Vignette",
    "category": "VAMPIRE Cinematic",
    "description": "Superellipse optical lens falloff with anamorphic roundness, feather softness, and tinted shadows.",
    "pointParams": [
      "center"
    ],
    "popupParams": [
      "mode"
    ]
  },
  {
    "id": "com.vampire.vfx.cinematic.film_gate",
    "name": "VAMPIRE Film Gate",
    "category": "VAMPIRE Cinematic",
    "description": "Cinema aperture letterbox and rounded gate frame mask with smooth subpixel feathering.",
    "pointParams": [],
    "popupParams": [
      "aspect_preset"
    ]
  },
  {
    "id": "com.vampire.vfx.cinematic.exposure",
    "name": "VAMPIRE Exposure",
    "category": "VAMPIRE Cinematic",
    "description": "Photometric linear-light exposure stop control with filmic contrast pivot, white balance temperature, and highlight rolloff.",
    "pointParams": [],
    "popupParams": []
  },
  {
    "id": "com.vampire.vfx.cinematic.color_bleed",
    "name": "VAMPIRE Color Bleed",
    "category": "VAMPIRE Cinematic",
    "description": "Analog chroma subsampling and lateral color smear preserving crisp luminance detail.",
    "pointParams": [],
    "popupParams": []
  },
  {
    "id": "com.vampire.vfx.cinematic.atmospheric_haze",
    "name": "VAMPIRE Atmospheric Haze",
    "category": "VAMPIRE Cinematic",
    "description": "Aerial perspective depth haze with anisotropic Mie sun scattering, ground mist gradient, and drifting atmospheric wisps.",
    "pointParams": [
      "light_pos"
    ],
    "popupParams": []
  },
  {
    "id": "com.vampire.vfx.transition.flash",
    "name": "VAMPIRE Flash Transition",
    "category": "VAMPIRE Transitions",
    "description": "Exposure and highlight bloom flash transition with Slow In/Out curve shaping and optional incoming clip crossfade.",
    "pointParams": [],
    "popupParams": [
      "mode"
    ]
  },
  {
    "id": "com.vampire.vfx.transition.light_sweep",
    "name": "VAMPIRE Light Sweep",
    "category": "VAMPIRE Transitions",
    "description": "Sweeping optical light beam transition that cuts across the frame with a bright volumetric edge.",
    "pointParams": [],
    "popupParams": [
      "mode"
    ]
  },
  {
    "id": "com.vampire.vfx.transition.zoom",
    "name": "VAMPIRE Zoom Transition",
    "category": "VAMPIRE Transitions",
    "description": "Optical speed-ramp zoom crash transition with radial streak blur and edge chromatic dispersion.",
    "pointParams": [
      "center"
    ],
    "popupParams": [
      "mode"
    ]
  },
  {
    "id": "com.vampire.vfx.transition.glitch",
    "name": "VAMPIRE Glitch Transition",
    "category": "VAMPIRE Transitions",
    "description": "Midpoint-peaking digital corruption cut with stochastic block swaps between A and B clips, slice tears, and RGB shift.",
    "pointParams": [],
    "popupParams": [
      "mode"
    ]
  },
  {
    "id": "com.vampire.vfx.transition.radial_wipe",
    "name": "VAMPIRE Radial Wipe",
    "category": "VAMPIRE Transitions",
    "description": "Clock / multi-blade radial wipe with smooth edge feathering and optional luminous wipe edge.",
    "pointParams": [
      "center"
    ],
    "popupParams": [
      "mode"
    ]
  },
  {
    "id": "com.vampire.vfx.transition.dissolve",
    "name": "VAMPIRE Dissolve",
    "category": "VAMPIRE Transitions",
    "description": "Optical linear, filmic additive dip, luma key, and turbulent burn dissolve transitions.",
    "pointParams": [],
    "popupParams": [
      "style",
      "mode"
    ]
  },
  {
    "id": "com.vampire.vfx.transition.blur",
    "name": "VAMPIRE Blur Transition",
    "category": "VAMPIRE Transitions",
    "description": "Soft-focus whip-blur transition peaking across midpoint with smooth Gaussian + directional smear.",
    "pointParams": [],
    "popupParams": [
      "mode"
    ]
  },
  {
    "id": "com.vampire.vfx.transition.distortion",
    "name": "VAMPIRE Distortion Transition",
    "category": "VAMPIRE Transitions",
    "description": "Swirl and radial warp transition with midpoint velocity peak and chromatic fringe separation.",
    "pointParams": [
      "center"
    ],
    "popupParams": [
      "mode"
    ]
  }
];
  var PRESETS = [
  {
    "id": "vampire.preset.cinematic_glow",
    "name": "Cinematic Glow",
    "category": "Light & Glow",
    "description": "Warm Hollywood highlight bloom with subtle chromatic RGB dispersion.",
    "steps": [
      {
        "effectId": "com.vampire.vfx.light.advanced_glow",
        "displayName": "VAMPIRE Advanced Glow",
        "enabled": true,
        "params": [
          {
            "k": "blend_mode",
            "v": 1
          },
          {
            "k": "color",
            "v": [
              1,
              0.91,
              0.78,
              1
            ]
          },
          {
            "k": "intensity",
            "v": 1.85
          },
          {
            "k": "radius",
            "v": 48
          },
          {
            "k": "saturation",
            "v": 1.15
          },
          {
            "k": "spread",
            "v": 1.25
          },
          {
            "k": "threshold",
            "v": 0.55
          }
        ]
      }
    ]
  },
  {
    "id": "vampire.preset.dreamy_bloom",
    "name": "Dreamy Bloom",
    "category": "Light & Glow",
    "description": "Soft pastel highlight bloom paired with gentle halation wrap.",
    "steps": [
      {
        "effectId": "com.vampire.vfx.light.cinematic_bloom",
        "displayName": "VAMPIRE Cinematic Bloom",
        "enabled": true,
        "params": [
          {
            "k": "intensity",
            "v": 1.4
          },
          {
            "k": "knee",
            "v": 0.45
          },
          {
            "k": "radius",
            "v": 64
          },
          {
            "k": "threshold",
            "v": 0.42
          },
          {
            "k": "tint",
            "v": [
              1,
              0.88,
              0.95,
              1
            ]
          },
          {
            "k": "warmth",
            "v": 0.18
          }
        ]
      },
      {
        "effectId": "com.vampire.vfx.light.soft_light",
        "displayName": "VAMPIRE Soft Light",
        "enabled": true,
        "params": [
          {
            "k": "mix",
            "v": 28
          },
          {
            "k": "radius",
            "v": 18
          }
        ]
      }
    ]
  },
  {
    "id": "vampire.preset.cyberpunk_neon",
    "name": "Cyberpunk Neon",
    "category": "Light & Glow",
    "description": "Electric magenta-violet neon edge bloom with subtle lateral chromatic split.",
    "steps": [
      {
        "effectId": "com.vampire.vfx.light.neon_glow",
        "displayName": "VAMPIRE Neon Glow",
        "enabled": true,
        "params": [
          {
            "k": "fringe_color",
            "v": [
              0.18,
              0.82,
              1,
              1
            ]
          },
          {
            "k": "intensity",
            "v": 2.2
          },
          {
            "k": "primary_color",
            "v": [
              1,
              0.12,
              0.55,
              1
            ]
          },
          {
            "k": "radius",
            "v": 42
          },
          {
            "k": "saturation",
            "v": 1.4
          },
          {
            "k": "threshold",
            "v": 0.45
          }
        ]
      },
      {
        "effectId": "com.vampire.vfx.distort.chromatic_aberration",
        "displayName": "VAMPIRE Chromatic Aberration",
        "enabled": true,
        "params": [
          {
            "k": "mix",
            "v": 75
          },
          {
            "k": "radial_amount",
            "v": 12
          }
        ]
      }
    ]
  },
  {
    "id": "vampire.preset.anamorphic_streak",
    "name": "Anamorphic Streak",
    "category": "Light & Glow",
    "description": "Crisp horizontal cyan-blue anamorphic streaks with wide specular flare.",
    "steps": [
      {
        "effectId": "com.vampire.vfx.light.streaks",
        "displayName": "VAMPIRE Streaks",
        "enabled": true,
        "params": [
          {
            "k": "angle",
            "v": 0
          },
          {
            "k": "color",
            "v": [
              0.38,
              0.72,
              1,
              1
            ]
          },
          {
            "k": "intensity",
            "v": 2.1
          },
          {
            "k": "length",
            "v": 95
          },
          {
            "k": "threshold",
            "v": 0.65
          }
        ]
      },
      {
        "effectId": "com.vampire.vfx.cinematic.vignette",
        "displayName": "VAMPIRE Cinematic Vignette",
        "enabled": true,
        "params": [
          {
            "k": "amount",
            "v": 38
          },
          {
            "k": "radius",
            "v": 0.82
          }
        ]
      }
    ]
  },
  {
    "id": "vampire.preset.vintage_film",
    "name": "Vintage Film",
    "category": "Cinematic",
    "description": "35mm celluloid look with warm exposure, organic grain, subtle damage, and gate vignette.",
    "steps": [
      {
        "effectId": "com.vampire.vfx.cinematic.exposure",
        "displayName": "VAMPIRE Exposure",
        "enabled": true,
        "params": [
          {
            "k": "contrast",
            "v": 1.12
          },
          {
            "k": "exposure_ev",
            "v": 0.15
          },
          {
            "k": "saturation",
            "v": 0.88
          },
          {
            "k": "temperature",
            "v": 0.22
          }
        ]
      },
      {
        "effectId": "com.vampire.vfx.stylize.film_grain",
        "displayName": "VAMPIRE Film Grain",
        "enabled": true,
        "params": [
          {
            "k": "amount",
            "v": 32
          },
          {
            "k": "size",
            "v": 1.35
          }
        ]
      },
      {
        "effectId": "com.vampire.vfx.cinematic.film_damage",
        "displayName": "VAMPIRE Film Damage",
        "enabled": true,
        "params": [
          {
            "k": "dust",
            "v": 35
          },
          {
            "k": "flicker",
            "v": 12
          },
          {
            "k": "mix",
            "v": 65
          },
          {
            "k": "scratches",
            "v": 28
          }
        ]
      },
      {
        "effectId": "com.vampire.vfx.cinematic.vignette",
        "displayName": "VAMPIRE Cinematic Vignette",
        "enabled": true,
        "params": [
          {
            "k": "amount",
            "v": 45
          },
          {
            "k": "softness",
            "v": 0.55
          }
        ]
      }
    ]
  },
  {
    "id": "vampire.preset.analog_vhs",
    "name": "Analog VHS",
    "category": "Stylization",
    "description": "1990s magnetic tape look with chroma bleed, scanlines, tracking jitter, and head-switching noise.",
    "steps": [
      {
        "effectId": "com.vampire.vfx.stylize.vhs",
        "displayName": "VAMPIRE VHS",
        "enabled": true,
        "params": [
          {
            "k": "chroma_bleed",
            "v": 55
          },
          {
            "k": "scanlines",
            "v": 45
          },
          {
            "k": "tape_noise",
            "v": 35
          },
          {
            "k": "tracking_error",
            "v": 45
          }
        ]
      },
      {
        "effectId": "com.vampire.vfx.cinematic.color_bleed",
        "displayName": "VAMPIRE Color Bleed",
        "enabled": true,
        "params": [
          {
            "k": "distance",
            "v": 10
          },
          {
            "k": "mix",
            "v": 50
          }
        ]
      }
    ]
  },
  {
    "id": "vampire.preset.dream_sequence",
    "name": "Dream Sequence",
    "category": "Blur & Focus",
    "description": "Ethereal selective focus vignette paired with soft bloom and gentle radial shimmer.",
    "steps": [
      {
        "effectId": "com.vampire.vfx.blur.selective_focus",
        "displayName": "VAMPIRE Selective Focus",
        "enabled": true,
        "params": [
          {
            "k": "blur_radius",
            "v": 14
          },
          {
            "k": "focal_size",
            "v": 0.42
          },
          {
            "k": "mode",
            "v": 1
          }
        ]
      },
      {
        "effectId": "com.vampire.vfx.light.soft_light",
        "displayName": "VAMPIRE Soft Light",
        "enabled": true,
        "params": [
          {
            "k": "mix",
            "v": 52
          },
          {
            "k": "radius",
            "v": 26
          },
          {
            "k": "warmth",
            "v": 0.25
          }
        ]
      }
    ]
  },
  {
    "id": "vampire.preset.atmospheric_light",
    "name": "Atmospheric Light",
    "category": "Cinematic",
    "description": "Volumetric light rays streaming through misty atmospheric depth haze.",
    "steps": [
      {
        "effectId": "com.vampire.vfx.light.light_rays",
        "displayName": "VAMPIRE Light Rays",
        "enabled": true,
        "params": [
          {
            "k": "brightness",
            "v": 1.55
          },
          {
            "k": "color",
            "v": [
              1,
              0.94,
              0.84,
              1
            ]
          },
          {
            "k": "length",
            "v": 68
          },
          {
            "k": "threshold",
            "v": 0.52
          }
        ]
      },
      {
        "effectId": "com.vampire.vfx.cinematic.atmospheric_haze",
        "displayName": "VAMPIRE Atmospheric Haze",
        "enabled": true,
        "params": [
          {
            "k": "density",
            "v": 36
          },
          {
            "k": "haze_color",
            "v": [
              0.62,
              0.72,
              0.88,
              1
            ]
          }
        ]
      }
    ]
  },
  {
    "id": "vampire.preset.music_video_glitch",
    "name": "Music Video Glitch",
    "category": "Stylization",
    "description": "High-energy slice tears, RGB channel split, chromatic prism, and edge glow.",
    "steps": [
      {
        "effectId": "com.vampire.vfx.stylize.glitch",
        "displayName": "VAMPIRE Glitch",
        "enabled": true,
        "params": [
          {
            "k": "intensity",
            "v": 58
          },
          {
            "k": "rgb_shift",
            "v": 48
          },
          {
            "k": "slice_tears",
            "v": 65
          }
        ]
      },
      {
        "effectId": "com.vampire.vfx.stylize.rgb_split",
        "displayName": "VAMPIRE RGB Split",
        "enabled": true,
        "params": [
          {
            "k": "amount",
            "v": 14
          },
          {
            "k": "angle",
            "v": 12
          }
        ]
      }
    ]
  },
  {
    "id": "vampire.preset.dramatic_flash",
    "name": "Dramatic Flash",
    "category": "Transition",
    "description": "Overbright filmic exposure flash transition with peak bloom and directional blur.",
    "steps": [
      {
        "effectId": "com.vampire.vfx.transition.flash",
        "displayName": "VAMPIRE Flash Transition",
        "enabled": true,
        "params": [
          {
            "k": "flash_color",
            "v": [
              1,
              0.94,
              0.88,
              1
            ]
          },
          {
            "k": "glow_radius",
            "v": 55
          },
          {
            "k": "peak_brightness",
            "v": 3.2
          },
          {
            "k": "progress",
            "v": 50
          }
        ]
      }
    ]
  }
];

  var CATEGORIES = [
    "All Categories",
    "VAMPIRE Light & Glow",
    "VAMPIRE Blur & Focus",
    "VAMPIRE Distortion",
    "VAMPIRE Stylization",
    "VAMPIRE Cinematic",
    "VAMPIRE Transitions"
  ];

  function getActiveCompAndLayers() {
    var comp = app.project ? app.project.activeItem : null;
    if (!comp || !(comp instanceof CompItem)) {
      return { error: "Open or select an active Composition first." };
    }
    var layers = comp.selectedLayers;
    if (!layers || layers.length === 0) {
      if (comp.numLayers > 0) {
        layers = [comp.layer(1)];
      } else {
        return { error: "Select a layer in the Composition first." };
      }
    }
    return { comp: comp, layers: layers };
  }

  function applySingleEffect(fxMeta) {
    var target = getActiveCompAndLayers();
    if (target.error) return target.error;

    app.beginUndoGroup("Apply " + fxMeta.name);
    var count = 0;
    try {
      for (var i = 0; i < target.layers.length; i++) {
        var lyr = target.layers[i];
        var fxGroup = lyr.property("Effects");
        if (fxGroup && fxGroup.canAddProperty(fxMeta.id)) {
          fxGroup.addProperty(fxMeta.id);
          count++;
        }
      }
    } finally {
      app.endUndoGroup();
    }
    if (count === 0) return "Layer type cannot accept effects, or plugin not loaded.";
    return "Applied " + fxMeta.name + " to " + count + " layer(s).";
  }

  function findEffectMeta(effectId) {
    for (var i = 0; i < EFFECTS.length; i++) {
      if (EFFECTS[i].id === effectId) return EFFECTS[i];
    }
    return null;
  }

  function arrayContains(arr, item) {
    if (!arr) return false;
    for (var i = 0; i < arr.length; i++) if (arr[i] === item) return true;
    return false;
  }

  function applyPresetStack(preset) {
    var target = getActiveCompAndLayers();
    if (target.error) return target.error;

    app.beginUndoGroup("Apply VAMPIRE Preset: " + preset.name);
    var appliedSteps = 0;
    try {
      for (var li = 0; li < target.layers.length; li++) {
        var lyr = target.layers[li];
        var fxGroup = lyr.property("Effects");
        if (!fxGroup) continue;

        for (var si = 0; si < preset.steps.length; si++) {
          var step = preset.steps[si];
          if (!fxGroup.canAddProperty(step.effectId)) continue;
          var effProp = fxGroup.addProperty(step.effectId);
          if (!effProp) continue;
          effProp.enabled = step.enabled !== false;
          appliedSteps++;

          var meta = findEffectMeta(step.effectId);
          for (var pi = 0; pi < step.params.length; pi++) {
            var entry = step.params[pi];
            var p = effProp.property(entry.k);
            if (!p) continue;
            var val = entry.v;
            // ExtendScript Popup properties are 1-based while VAMPIRE manifests are 0-based.
            if (meta && arrayContains(meta.popupParams, entry.k)) {
              val = Number(val) + 1;
            } else if (meta && arrayContains(meta.pointParams, entry.k) && val instanceof Array && val.length === 2) {
              var w = lyr.width || target.comp.width || 1920;
              var h = lyr.height || target.comp.height || 1080;
              val = [val[0] * w, val[1] * h];
            }
            p.setValue(val);
          }
        }
      }
    } finally {
      app.endUndoGroup();
    }
    return "Applied '" + preset.name + "' (" + appliedSteps + " effect pass(es)) - all parameters remain editable.";
  }

  function keyframeSelectedEffects() {
    var target = getActiveCompAndLayers();
    if (target.error) return target.error;
    var t = target.comp.time;
    var keyed = 0;
    app.beginUndoGroup("Keyframe VAMPIRE Parameters");
    try {
      for (var i = 0; i < target.layers.length; i++) {
        var fxGroup = target.layers[i].property("Effects");
        if (!fxGroup) continue;
        for (var e = 1; e <= fxGroup.numProperties; e++) {
          var eff = fxGroup.property(e);
          if (!eff || String(eff.matchName).indexOf("com.vampire.") !== 0) continue;
          for (var p = 1; p <= eff.numProperties; p++) {
            var prop = eff.property(p);
            if (prop && prop.canVaryOverTime) {
              prop.setValueAtTime(t, prop.valueAtTime(t, false));
              keyed++;
            }
          }
        }
      }
    } finally {
      app.endUndoGroup();
    }
    return keyed > 0
      ? "Keyframed " + keyed + " VAMPIRE properties at " + t.toFixed(2) + "s."
      : "Apply a VAMPIRE effect on the selected layer first.";
  }

  // ---- Build ScriptUI Layout ----
  var ui = thisObj instanceof Panel
    ? thisObj
    : new Window("palette", "VAMPIRE VFX Suite", undefined, { resizeable: true });
  ui.orientation = "column";
  ui.alignChildren = ["fill", "top"];
  ui.spacing = 6;
  ui.margins = 10;

  // Branded Canvas Header
  var banner = ui.add("group");
  banner.preferredSize = [290, 34];
  banner.onDraw = function () {
    var g = this.graphics;
    var w = this.size.width;
    var h = this.size.height;
    var bg = g.newBrush(g.BrushType.SOLID_COLOR, [0.06, 0.065, 0.09, 1.0]);
    var bar = g.newBrush(g.BrushType.SOLID_COLOR, [0.88, 0.11, 0.28, 1.0]);
    var accent = g.newBrush(g.BrushType.SOLID_COLOR, [0.49, 0.23, 0.93, 1.0]);
    var txt = g.newPen(g.PenType.SOLID_COLOR, [0.94, 0.95, 0.98, 1.0], 1);
    var sub = g.newPen(g.PenType.SOLID_COLOR, [0.65, 0.68, 0.78, 1.0], 1);

    g.newPath(); g.rectPath(0, 0, w, h); g.fillPath(bg);
    g.newPath(); g.rectPath(0, h - 2, w * 0.55, 2); g.fillPath(bar);
    g.newPath(); g.rectPath(w * 0.55, h - 2, w * 0.45, 2); g.fillPath(accent);
    g.drawString("VAMPIRE VFX", txt, 10, 4);
    g.drawString("54 Effects - 10 Presets", sub, 10, 18);
  };

  // Category & Search Filters
  var filterGrp = ui.add("group");
  filterGrp.orientation = "row";
  filterGrp.alignChildren = ["fill", "center"];
  var catDrop = filterGrp.add("dropdownlist", undefined, CATEGORIES);
  catDrop.selection = 0;
  var searchBox = ui.add("edittext", undefined, "");
  searchBox.helpTip = "Filter effects by name or keyword";

  // Effects Browser
  ui.add("statictext", undefined, "Effects (Double-click or click Apply):");
  var effList = ui.add("listbox", undefined, []);
  effList.preferredSize = [290, 180];

  var effDesc = ui.add("statictext", undefined, "Select an effect to inspect.", { multiline: true });
  effDesc.preferredSize = [290, 34];

  var effActions = ui.add("group");
  effActions.orientation = "row";
  effActions.alignChildren = ["fill", "center"];
  var btnApplyEff = effActions.add("button", undefined, "Apply Selected Effect");
  var btnKeyAll = effActions.add("button", undefined, "Keyframe @ Playhead");

  // Presets Browser
  ui.add("statictext", undefined, "VAMPIRE Look Presets (Editable Stacks):");
  var preList = ui.add("listbox", undefined, []);
  preList.preferredSize = [290, 130];
  for (var pi = 0; pi < PRESETS.length; pi++) {
    preList.add("item", PRESETS[pi].name + "  [" + PRESETS[pi].steps.length + " fx]");
  }
  if (preList.items.length > 0) preList.selection = 0;

  var btnApplyPre = ui.add("button", undefined, "Apply Preset Stack to Layer");
  var statusLbl = ui.add("statictext", undefined, "Ready — " + EFFECTS.length + " VAMPIRE plugins registered.");

  var visibleEffects = [];

  function refreshEffectList() {
    var cat = catDrop.selection ? catDrop.selection.text : "All Categories";
    var q = String(searchBox.text || "").toLowerCase();
    effList.removeAll();
    visibleEffects = [];
    for (var i = 0; i < EFFECTS.length; i++) {
      var e = EFFECTS[i];
      if (cat !== "All Categories" && e.category !== cat) continue;
      if (q.length > 0) {
        var hay = (e.name + " " + e.category + " " + e.description).toLowerCase();
        if (hay.indexOf(q) < 0) continue;
      }
      visibleEffects.push(e);
      effList.add("item", e.name.replace("VAMPIRE ", "") + "  (" + e.category.replace("VAMPIRE ", "") + ")");
    }
    if (effList.items.length > 0) {
      effList.selection = 0;
      effDesc.text = visibleEffects[0].description;
    } else {
      effDesc.text = "No matching VAMPIRE effects.";
    }
  }

  catDrop.onChange = refreshEffectList;
  searchBox.onChanging = refreshEffectList;

  effList.onChange = function () {
    if (!effList.selection) return;
    var fx = visibleEffects[effList.selection.index];
    if (fx) effDesc.text = fx.description;
  };

  effList.onDoubleClick = function () {
    if (!effList.selection) return;
    var fx = visibleEffects[effList.selection.index];
    if (fx) statusLbl.text = applySingleEffect(fx);
  };

  btnApplyEff.onClick = function () {
    if (!effList.selection) {
      statusLbl.text = "Select an effect first.";
      return;
    }
    var fx = visibleEffects[effList.selection.index];
    if (fx) statusLbl.text = applySingleEffect(fx);
  };

  btnApplyPre.onClick = function () {
    if (!preList.selection) {
      statusLbl.text = "Select a preset first.";
      return;
    }
    var pre = PRESETS[preList.selection.index];
    if (pre) statusLbl.text = applyPresetStack(pre);
  };

  btnKeyAll.onClick = function () {
    statusLbl.text = keyframeSelectedEffects();
  };

  refreshEffectList();
  ui.layout.layout(true);
  if (ui instanceof Window) ui.show();
})(this);
