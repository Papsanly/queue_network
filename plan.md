# План реалізації моделі лікарні (Задача 2)

## Топологія мережі

```
create (exp, mean=15, присвоєння типу за ймовірністю)
  → admission_doctor (2 лікарі, пріоритетна черга тип1 першим)
      час обслуговування залежить від типу: тип1=15, тип2=40, тип3=30
    → [тип 1] escort (3 супровідних, Uniform 3-8) → dispose_ward
    → [тип 2,3] travel_to_lab (infinite devices, delay Uniform 2-5)
      → lab_registration (1 реєстратор, Erlang k=3 mean=4.5)
        → lab_analysis (2 лаборанти, Erlang k=2 mean=4)
          → [тип 2] travel_from_lab (infinite devices, delay Uniform 2-5, зміна типу 2→1)
                → admission_doctor (повторно, як тип 1) → escort → dispose_ward
          → [тип 3] dispose_exit
```

## Статистика яку треба зібрати

- [x] Час перебування хворого в системі (тип 1 і 2: від прибуття до доставки в палату; тип 3: від прибуття до виходу з лабораторії)
- [x] Інтервал між прибуттями хворих у лабораторію

---

## Фаза 1: Зміни в ядрі

### 1.1 Metadata Store (`metadata.rs`)
- [x] `type PatientType = u8`
- [x] `type MetadataStore = Rc<RefCell<HashMap<usize, PatientType>>>`
- [x] Допоміжні функції: `get_type(store, event_id)`, `set_type(store, event_id, patient_type)`
- [x] Додати `mod metadata` в `main.rs`

### 1.2 Devices — підтримка нескінченних (`devices.rs`)
- [x] Замінити `workers: Vec<Option<usize>>` на `active: HashSet<usize>`
- [x] Додати `capacity: Option<usize>` — `None` = нескінченність
- [x] `Devices::new(count: usize)` — скінченні devices
- [x] `Devices::infinite()` — нескінченні devices
- [x] `idle()` — для infinite повертає `usize::MAX`
- [x] `load()` / `unload()` — працюють через HashSet
- [x] `workload()` — для infinite повертає 0.0
- [x] `active_events()` — ітератор по активних event_id (для init)
- [x] Оновити Stats/StepStats

### 1.3 Зняти генерики з ProcessBlock (`blocks/process.rs`)
- [x] Замінити `D: Distribution<f32>` на `delay_fn: Box<dyn Fn(usize) -> Duration>`
- [x] Замінити `R: Router` на `router: Box<dyn Router>`
- [x] Додати `on_enter: Option<Box<dyn Fn(usize, Duration)>>` — callback при process_in (для зміни типу)
- [x] Спростити builder (без type-state генериків)
- [x] Оновити `init()` — використовувати `devices.active_events()` + `delay_fn`
- [x] Фікс: event_durations reset при повторному вході (Duration overflow fix)

### 1.4 Зняти генерики з CreateBlock (`blocks/create.rs`)
- [x] Замінити `D: Distribution<f32>` на `delay_fn: Box<dyn Fn(usize) -> Duration>`
- [x] Замінити `R: Router` на `router: Box<dyn Router>`
- [x] Додати `on_create: Option<Box<dyn Fn(usize, Duration)>>` — callback для присвоєння типу
- [x] Спростити builder

### 1.5 Додати `on_dispose` до DisposeBlock (`blocks/dispose.rs`)
- [x] `on_dispose: Option<Box<dyn Fn(usize, Duration)>>` — callback при dispose
- [x] Builder method `on_dispose()`

### 1.6 Зміна сигнатури `Router::next()`
- [x] `routers/mod.rs` — додати `event_id: usize` параметр
- [x] `routers/direct.rs` — оновити (ігнорує event_id)
- [x] `routers/probability.rs` — оновити (ігнорує event_id)
- [x] `routers/shortest_queue.rs` — оновити (ігнорує event_id)
- [x] `routers/priority.rs` — оновити (ігнорує event_id)

### 1.7 Зміна сигнатури `Block::next()`
- [x] `blocks/mod.rs` — додати `event_id: usize` параметр
- [x] `blocks/create.rs` — оновити
- [x] `blocks/process.rs` — оновити
- [x] `blocks/dispose.rs` — оновити

### 1.8 Оновити simulation loop (`network.rs`)
- [x] Передавати `id` (event_id) в `block.next(blocks, id)`
- [x] Зробити `event_durations` публічним

---

## Фаза 2: Нові компоненти

### 2.1 PriorityQueue (`queues/priority.rs`)
- [x] Тримає `MetadataStore` + пріоритетний тип (u8)
- [x] `dequeue()` — спочатку пацієнти пріоритетного типу, потім FIFO серед решти
- [x] Імплементувати `Queue`, `Stats`, `StepStats`
- [x] Додати в `queues/mod.rs`

### 2.2 TypeRouter (`routers/type_router.rs`)
- [x] Тримає `MetadataStore` + `HashMap<u8, BlockId>`
- [x] Маршрутизація за типом пацієнта з metadata store
- [x] Підтримка кількох типів на один маршрут (наприклад тип 2 і 3 → lab)
- [x] Імплементувати `Router`
- [x] Додати в `routers/mod.rs`

### 2.3 Erlang розподіл (`distributions.rs`)
- [x] Helper функція `erlang(k, mean) -> Gamma` (Erlang(k, mean) = Gamma(shape=k, scale=mean/k))
- [x] Helper `delay_from(dist) -> Box<dyn Fn(usize) -> Duration>` для обгортки розподілів

---

## Фаза 3: Збірка моделі лікарні (`main.rs`)

### 3.1 Ініціалізація
- [x] Створити `MetadataStore`
- [x] Створити всі розподіли
- [x] Створити shared statistics collectors (lab_arrivals, arrival_times, original_types, completion_times)

### 3.2 Блоки мережі
- [x] `create` — Exp(mean=15), on_create записує тип за ймовірністю (0.5/0.1/0.4)
- [x] `admission_doctor` — 2 devices, PriorityQueue (тип 1 першим), delay_fn залежить від типу (15/40/30)
- [x] TypeRouter після admission: тип1→escort, тип2,3→travel_to_lab
- [x] `escort` — 3 devices, Uniform(3, 8), черга без ліміту
- [x] `travel_to_lab` — infinite devices, Uniform(2, 5), on_enter записує час прибуття в лаб
- [x] `lab_registration` — 1 device, Erlang(k=3, mean=4.5), черга FIFO
- [x] `lab_analysis` — 2 devices, Erlang(k=2, mean=4), черга FIFO
- [x] TypeRouter після lab_analysis: тип2→travel_from_lab, тип3→dispose_exit
- [x] `travel_from_lab` — infinite devices, Uniform(2, 5), on_enter змінює тип 2→1
- [x] DirectRouter після travel_from_lab → admission_doctor
- [x] `dispose_ward` — для тип 1 і 2 (після escort), on_dispose записує completion
- [x] `dispose_exit` — для тип 3 (після лабораторії), on_dispose записує completion

### 3.3 Статистика
- [x] Збір часу перебування в системі по кожному пацієнту (за типом)
- [x] Збір інтервалів між прибуттями в лабораторію
- [x] Виведення результатів

---

## Фаза 4: Тестування та верифікація

- [x] Компіляція без помилок
- [x] Запустити модель, перевірити що пацієнти коректно проходять маршрути
- [x] Перевірити що тип 2 повертається як тип 1
- [x] Перевірити пріоритетну чергу (тип 1 обслуговується першим)
- [x] Перевірити статистику на адекватність
- [ ] Прибрати unused warnings

---

## Порядок реалізації

1. ~~`metadata.rs`~~ ✅
2. ~~`devices.rs` — підтримка infinite~~ ✅
3. ~~`routers/mod.rs` — зміна сигнатури `Router::next()` + оновлення всіх роутерів~~ ✅
4. ~~`routers/type_router.rs` — новий роутер~~ ✅
5. ~~`queues/priority.rs` — нова черга~~ ✅
6. ~~`blocks/mod.rs` — зміна сигнатури `Block::next()`~~ ✅
7. ~~`blocks/process.rs` — зняти генерики, додати delay_fn, on_enter~~ ✅
8. ~~`blocks/create.rs` — зняти генерики, додати delay_fn, on_create~~ ✅
9. ~~`blocks/dispose.rs` — додати on_dispose~~ ✅
10. ~~`network.rs` — оновити simulation loop~~ ✅
11. ~~`distributions.rs` — erlang helper, delay_from helper~~ ✅
12. ~~`main.rs` — збірка моделі лікарні~~ ✅