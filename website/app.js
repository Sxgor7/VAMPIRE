(() => {
  const data = window.VAMPIRE_DATA;
  const filterWrap = document.getElementById('effect-filters');
  const effectsGrid = document.getElementById('effects-grid');
  const presetsGrid = document.getElementById('presets-grid');
  const searchInput = document.getElementById('effect-search');

  let activeCat = 'All';

  function renderFilters() {
    filterWrap.innerHTML = '';
    for (const cat of data.categories) {
      const count = cat === 'All'
        ? data.effects.length
        : data.effects.filter((e) => e.category === cat).length;
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = `chip${activeCat === cat ? ' active' : ''}`;
      btn.role = 'tab';
      btn.setAttribute('aria-selected', String(activeCat === cat));
      btn.textContent = `${cat} (${count})`;
      btn.addEventListener('click', () => {
        activeCat = cat;
        renderFilters();
        renderEffects();
      });
      filterWrap.appendChild(btn);
    }
  }

  function renderEffects() {
    const q = (searchInput.value || '').trim().toLowerCase();
    const list = data.effects.filter((e) => {
      if (activeCat !== 'All' && e.category !== activeCat) return false;
      if (!q) return true;
      return e.name.toLowerCase().includes(q) || e.category.toLowerCase().includes(q);
    });

    effectsGrid.innerHTML = '';
    if (list.length === 0) {
      effectsGrid.innerHTML = '<div class="fx-item"><span class="fx-name">No matching effects</span><span class="fx-cat">Try another search term</span></div>';
      return;
    }

    for (const fx of list) {
      const card = document.createElement('div');
      card.className = 'fx-item';
      card.innerHTML = `<span class="fx-name">${fx.name}</span><span class="fx-cat">${fx.category}</span>`;
      effectsGrid.appendChild(card);
    }
  }

  function renderPresets() {
    presetsGrid.innerHTML = '';
    for (const p of data.presets) {
      const el = document.createElement('div');
      el.className = 'preset-pill';
      el.innerHTML = `<strong>${p.name}</strong><span>${p.desc}</span>`;
      presetsGrid.appendChild(el);
    }
  }

  searchInput.addEventListener('input', renderEffects);
  renderFilters();
  renderEffects();
  renderPresets();

  // Mobile nav toggle
  const navToggle = document.getElementById('nav-toggle');
  const navLinks = document.getElementById('nav-links');
  navToggle.addEventListener('click', () => {
    const open = navLinks.classList.toggle('open');
    navToggle.setAttribute('aria-expanded', String(open));
  });
  navLinks.querySelectorAll('a').forEach((a) => {
    a.addEventListener('click', () => {
      navLinks.classList.remove('open');
      navToggle.setAttribute('aria-expanded', 'false');
    });
  });

  // Installation tabs
  const tabBtns = document.querySelectorAll('.tab-btn');
  const tabPanels = document.querySelectorAll('.tab-panel');
  tabBtns.forEach((btn) => {
    btn.addEventListener('click', () => {
      const id = btn.dataset.tab;
      tabBtns.forEach((b) => b.classList.toggle('active', b === btn));
      tabPanels.forEach((p) => p.classList.toggle('active', p.id === `tab-${id}`));
    });
  });

  // Copy buttons
  document.querySelectorAll('.copy-btn').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const el = document.getElementById(btn.dataset.copy);
      if (!el) return;
      try {
        await navigator.clipboard.writeText(el.textContent);
        const orig = btn.textContent;
        btn.textContent = 'Copied';
        setTimeout(() => { btn.textContent = orig; }, 1400);
      } catch {
        btn.textContent = 'Select & Copy';
      }
    });
  });

  // Screenshot lightbox
  const lightbox = document.getElementById('lightbox');
  const lbImg = document.getElementById('lightbox-img');
  const lbCap = document.getElementById('lightbox-caption');
  const lbClose = document.getElementById('lightbox-close');

  function closeLightbox() {
    lightbox.hidden = true;
    lbImg.src = '';
  }

  document.querySelectorAll('.shot-card').forEach((card) => {
    card.addEventListener('click', () => {
      const img = card.querySelector('img');
      if (!img) return;
      lbImg.src = img.src;
      lbImg.alt = img.alt;
      lbCap.textContent = card.dataset.caption || img.alt;
      lightbox.hidden = false;
    });
  });
  lbClose.addEventListener('click', closeLightbox);
  lightbox.addEventListener('click', (e) => {
    if (e.target === lightbox) closeLightbox();
  });
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && !lightbox.hidden) closeLightbox();
  });

  // Smooth scroll reveal
  const reveals = document.querySelectorAll('.reveal');
  if ('IntersectionObserver' in window) {
    const io = new IntersectionObserver((entries) => {
      for (const entry of entries) {
        if (entry.isIntersecting) {
          entry.target.classList.add('visible');
          io.unobserve(entry.target);
        }
      }
    }, { threshold: 0.12 });
    reveals.forEach((el) => io.observe(el));
  } else {
    reveals.forEach((el) => el.classList.add('visible'));
  }
})();
