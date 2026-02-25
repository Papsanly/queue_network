# План реалізації моделі лікарні (Задача 2)

## Топологія мережі

```
create (exp, mean=15, присвоєння типу за ймовірністю)
  → admission_doctor (2 лікарі, пріоритетна черга тип1 першим)
      час обслуговування залежить від типу: тип1=15, тип2=40, тип3=30
    → [тип 1] escort (3 супровідних, Uniform 3-8) → dispose_ward
    → [тип 2,3] travel_to_lab (delay, Uniform 2-5)
      → lab_registration (1 реєстратор, Erlang k=3 mean=4.5)
        → lab_analysis (2 лаборанти, Erlang k=2 mean=4)
          → [тип 2] travel_from_lab (delay, Uniform 2-5, зміна типу 2→1)
                → admission_doctor (повторно, як тип 1) → escort → dispose_ward
          → [тип 3] dispose_exit
```

## Статистика яку треба зібрати

- [ ] Час перебування хворого в системі (тип 1 і 2: від прибуття до доставки в палату; тип 3: від прибуття до виходу з лабораторії)
- [ ] Інтервал між прибуттями хворих у лабораторію

---

## Фаза 1: Зміни в ядрі

### 1.1 Metadata Store
- [ ] Створити `src/metadata.rs`
  - [ ] `type PatientType = u8`
  - [ ] `type MetadataStore = Rc<RefCell<HashMap<usize, PatientType>>>`
  - [ ] Допоміжні функції: `get_type(store, event_id)`, `set_type(store, event_id, patient_type)`
- [ ] Додати `mod metadata` в `main.rs`

### 1.2 Зміна сигнатури `Router::next()`
- [ ] `routers/mod.rs` — додати `event_id: usize` параметр до `Router::next()`
- [ ] `routers/direct.rs` — оновити `DirectRouter` (ігнорує event_id)
- [ ] `routers/probability.rs` — оновити `ProbabilityRouter` (ігнорує event_id)
- [ ] `routers/shortest_queue.rs` — оновити `ShortestQueueRouter` (ігнорує event_id)
- [ ] `routers/priority.rs` — оновити `PriorityRouter` (ігнорує event_id)

### 1.3 Зміна сигнатури `Block::next()`
- [ ] `blocks/mod.rs` — додати `event_id: usize` параметр до `Block::next()`
- [ ] `blocks/create.rs` — оновити `CreateBlock`
- [ ] `blocks/process.rs` — оновити `ProcessBlock`
- [ ] `blocks/dispose.rs` — оновити `DisposeBlock`

### 1.4 Оновити simulation loop
- [ ] `network.rs` — передавати `event_id` (він же `id`) в `block.next(blocks, id)`

---

## Фаза 2: Нові компоненти

### 2.1 PriorityQueue (`queues/priority.rs`)
- [ ] Створити `PriorityQueue` що тримає `MetadataStore`
- [ ] `dequeue()` — спочатку пацієнти з пріоритетним типом (тип 1), потім FIFO серед решти
- [ ] Імплементувати `Queue`, `Stats`, `StepStats` трейти
- [ ] Додати в `queues/mod.rs`

### 2.2 TypeRouter (`routers/type_router.rs`)
- [ ] Створити `TypeRouter` з `MetadataStore` + `HashMap<u8, BlockId>`
- [ ] Маршрутизація: дивиться тип пацієнта → повертає відповідний блок
- [ ] Імплементувати `Router` трейт
- [ ] Додати в `routers/mod.rs`

### 2.3 Type-dependent ProcessBlock
- [ ] Модифікувати `ProcessBlock` — замість одного `Distribution<f32>` підтримати `Box<dyn Fn() -> Duration>` як delay function
- [ ] АБО створити новий `TypeProcessBlock` з `HashMap<u8, Box<dyn Distribution>>` + `MetadataStore`
- [ ] АБО зробити ProcessBlock generic over delay provider trait
- [ ] Рішення: створити **новий** `TypeProcessBlock` щоб не ламати існуючий для задачі банку

### 2.4 TransformBlock (`blocks/transform.rs`)
- [ ] Блок який змінює тип пацієнта (наприклад тип 2 → тип 1 після лабораторії)
- [ ] Тримає `MetadataStore` + transformation function
- [ ] Працює як pass-through: отримує In, одразу генерує Out
- [ ] Імплементувати `Block`, `Stats`, `StepStats`
- [ ] Додати в `blocks/mod.rs`

### 2.5 DelayBlock або ProcessBlock без черги
- [ ] Для моделювання travel times (Uniform 2-5, Uniform 3-8)
- [ ] По суті ProcessBlock з великою кількістю devices і без обмеження черги
- [ ] Рішення: використати звичайний `ProcessBlock` з достатньою кількістю devices (наприклад 100) і без черги, або зробити devices count = usize::MAX

### 2.6 Erlang розподіл
- [ ] Переконатися що `rand_distr::Gamma` є в залежностях (вже є через `rand_distr`)
- [ ] Erlang(k, mean) = Gamma(shape=k, scale=mean/k)
- [ ] Додати helper функцію або alias в `distributions.rs`

### 2.7 Присвоєння типу при створенні
- [ ] В `CreateBlock` або одразу після: присвоїти тип за ймовірністю (0.5/0.1/0.4)
- [ ] Рішення: `ProbabilityRouter` який також записує тип в `MetadataStore`
- [ ] АБО: додати hook в CreateBlock `on_create(event_id)` що записує тип
- [ ] АБО: створити блок-splitter після create який записує тип і одразу передає в admission

---

## Фаза 3: Збірка моделі лікарні (`main.rs`)

### 3.1 Ініціалізація
- [ ] Створити `MetadataStore`
- [ ] Створити всі розподіли

### 3.2 Блоки мережі
- [ ] `create` — Exp(mean=15), перший пацієнт одразу (або в момент 0)
- [ ] Механізм присвоєння типу (0.5/0.1/0.4) + запис у MetadataStore
- [ ] `admission_doctor` — 2 devices, PriorityQueue (тип 1 першим), type-dependent час (15/40/30)
- [ ] TypeRouter після admission: тип1→escort, тип2,3→travel_to_lab
- [ ] `escort` — 3 devices, Uniform(3, 8), черга необмежена
- [ ] `travel_to_lab` — delay block, Uniform(2, 5)
- [ ] `lab_registration` — 1 device, Erlang(k=3, mean=4.5), черга FIFO
- [ ] `lab_analysis` — 2 devices, Erlang(k=2, mean=4), черга FIFO
- [ ] TypeRouter після lab_analysis: тип2→travel_from_lab, тип3→dispose_exit
- [ ] `travel_from_lab` — delay block, Uniform(2, 5) + transform тип2→тип1
- [ ] Router після travel_from_lab → admission_doctor
- [ ] `dispose_ward` — для тип 1 і 2 (після escort)
- [ ] `dispose_exit` — для тип 3 (після лабораторії)

### 3.3 Статистика
- [ ] Збір часу перебування в системі по кожному пацієнту (за типом)
- [ ] Збір інтервалів між прибуттями в лабораторію
- [ ] Виведення результатів

---

## Фаза 4: Тестування та верифікація

- [ ] Запустити модель, перевірити що пацієнти коректно проходять маршрути
- [ ] Перевірити що тип 2 повертається як тип 1
- [ ] Перевірити пріоритетну чергу (тип 1 обслуговується першим)
- [ ] Перевірити статистику на адекватність
- [ ] Порівняти з аналітичними очікуваннями (завантаження ~ arrival_rate * service_time / num_servers)

---

## Порядок реалізації (з мінімальними конфліктами)

1. `metadata.rs` (ні від чого не залежить)
2. Зміна `Router::next()` сигнатури + оновлення всіх роутерів
3. Зміна `Block::next()` сигнатури + оновлення всіх блоків
4. Оновлення `network.rs` simulation loop
5. `PriorityQueue`
6. `TypeRouter`
7. `TypeProcessBlock` (або модифікація ProcessBlock)
8. `TransformBlock`
9. Erlang helper в `distributions.rs`
10. Збірка моделі в `main.rs`
11. Статистика та тестування