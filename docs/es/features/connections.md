# Hilos, cables, potenciales y numeración

Cómo reciben las conexiones su cable, su color, su sección y su número, y cómo se numeran los dispositivos, las páginas y los hilos.

## Definiciones de potencial

**Definiciones de potencial** (*Conexiones › Potenciales…*): tipo (L, N, PE, CC +/−,
señal), tensión, color de hilo (códigos IEC 60757) y sección por potencial; los ajustes
predefinidos IEC 60204-1 (maquinaria, proyectos nuevos) e IEC 60445 (colores de fase).
Los hilos sin color / sección propios los toman de un hilo dibujado unido a ellos (o
continuado por un punto de interrupción), y si no del potencial de su conexión (también
detrás de bornes), y si no del valor predeterminado del proyecto para conexiones sin
potencial definido; los conductores de cable conservan los valores del cable.
Una conexión sin potencial propio toma el anterior a los polos de un aparato (nunca un conductor de protección) cuya
definición de función lo transmite (*El potencial continúa a través de los polos*: por
defecto interruptores automáticos, fusibles, interruptores diferenciales, guardamotores,
relés de sobrecarga, interruptores principales y contactos principales, un contador por
los pares que atraviesa la corriente), de modo que el hilo después de un interruptor
automático sigue siendo L1; los valores puestos a mano allí son los de la derivación y
no se notifican como diferencias.
La definición de función dice qué puntos de conexión forman un polo (*Corriente pasante*): las
integradas emparejan `1:2 3:4 5:6 7:8 N:N'`, `L1:T1`, `1/L1:2/T1` y similares de su símbolo,
sean cuales sean las designaciones del símbolo colocado; una definición del proyecto para un
símbolo con otros nombres declara sus propios pares. La verificación notifica un aparato de
protección cuya definición no tiene ningún par que corresponda.
Las propiedades del hilo muestran el valor automático y de dónde viene; lo usan las listas
de hilos, el cableado del armario, el llenado de canaletas, las punteras, los mazos y
el marcado. La comprobación notifica GNYE fuera de los conductores de protección y PE
en otros colores, valores manuales que difieren de la definición y potenciales sin
definición. *Ver › Colores de los hilos* (se guarda con el proyecto) dibuja los hilos en
su color en el esquema y en la exportación PDF / SVG; los hilos bicolores como GNYE se
dibujan discontinuos en su segundo color.
Los *códigos de color del proyecto* (en la misma ventana, o `set_wire_color_code`)
completan los de IEC 60757, cada uno con su nombre y el color con el que se dibuja, por
ejemplo `LBU` azul claro para el neutro y `DBU` azul oscuro para los circuitos de mando
DC; se aceptan allí donde se indica un color de hilo (hilos, potenciales, valor por
defecto, dos colores como `WH/LBU`) y las listas de hilos, las etiquetas de hilos y el
marcado los muestran tal como están escritos. Un código que usan hilos o potenciales no
se puede eliminar.

## Clases de conexión

Las **clases de conexión** (*Conexiones › Clases de conexión*) dan a los cables que
están separados eléctricamente pero siguen un mismo estándar – mando 24 V, seguridad,
señales analógicas – un color, una sección y un tipo de conductor comunes, sin unir sus
redes. El panel lista las clases con el número de cables de cada una; una clase se
renombra en su campo (Escape conserva el nombre anterior) y sus cables la siguen. Un
cable, varios cables o un punto de definición de conexión eligen su clase en el campo
*Clase de conexión* de las propiedades; un punto de definición da su clase a los cables
de su conexión. Un cable toma el color o la sección definidos en él o en un cable
dibujado unido a él, si no los de su clase o de la clase de un cable unido a él, si no
los de su potencial y, en último caso, el valor por defecto del proyecto: cambiar una
clase cambia todos sus cables sin valor propio. Eliminar una clase devuelve a sus
cables los valores de su potencial; renombrar o eliminar una clase cuyos cables están
en páginas publicadas pide la siguiente revisión. Las páginas copiadas a otro proyecto
traen las clases que le faltan al destino. La comprobación señala los cables de una
clase que el proyecto no tiene.

## Cables

Definiciones de cable (identificador, tipo, conductores, sección, longitud, artículo del
grupo de productos *Cables*). Los hilos se asignan a conductores (varios hilos a la vez
reciben los conductores libres en orden, los hilos de una misma conexión comparten un
conductor; *Subir* y *Bajar* del navegador de cables, o `move_cable_core`, cambian el orden
de los conductores, y con él qué conductor libre recibe el hilo siguiente, mientras los hilos
conservan el suyo); los conductores y el identificador del cable se muestran en el esquema, con
un trazo sobre el hilo donde lo cruza una línea de definición de cable del cable (si no,
al 30 % del hilo). La designación del conductor y el identificador del cable de un hilo
seleccionado se pueden arrastrar a su sitio y conservan su desplazamiento desde allí;
*Restablecer* en las propiedades del hilo (o `update_wire` con `core_offset` /
`cable_offset` vacíos) los vuelve a colocar automáticamente. Informes de resumen de
cables y
diagrama de cables, cables en la lista de materiales por longitud, comprobaciones de
cables desconocidos y de conductores usados dos veces o que no están en el cable.

## Definiciones de conexión y de cable

Los textos de los conductores de cable se mantienen automáticamente separados de la
línea de definición y de su hilo. La disposición comprueba las áreas de texto estimadas,
los demás textos de cable, los hilos, los gráficos de símbolos cercanos, los textos de
pines, propiedades e identificadores y los textos libres. Prueba un conjunto acotado de
posiciones cercanas en un orden determinista; no garantiza que todo dibujo abarrotado
tenga un lugar libre. Los conflictos restantes tienen un contorno rojo en el editor.
Los desplazamientos manuales existentes conservan su significado original y nunca se
restablecen en silencio.

Este cambio de representación se aplica también a los textos automáticos de los
proyectos existentes, incluidas las páginas liberadas y las exportaciones PDF/SVG.
Liberar una página protege sus datos frente a ediciones; no congela el motor de dibujo.
Los desplazamientos manuales conservan sus posiciones. Para tener un registro inalterado
de una versión anterior, conserve el PDF exportado en la liberación.
El editor calcula una disposición de página por fotograma y usa las áreas de texto
realmente dibujadas tanto para la selección como para el arrastre. Las exportaciones de
varias páginas reutilizan su índice del proyecto.

Pase el puntero sobre el texto de un conductor o sobre el identificador del cable junto
a un hilo para ver su zona de arrastre. Arrástrelo directamente para mover solo el
texto, sin seleccionar antes el hilo; esto funciona también con una selección múltiple
previa. Los extremos de hilo siguen siendo tiradores de geometría aparte.
Las páginas liberadas y los proyectos abiertos en solo lectura no se pueden cambiar así.

Seleccione una definición de cable y elija **Alinear textos de conductores…** en su
menú contextual, en la cinta Conexiones o en sus propiedades. Elija arriba/izquierda o
abajo/derecha y una distancia mínima. La página muestra una vista previa; nada cambia
hasta **Aplicar**. Los textos de los conductores cruzados de ese cable en esta página se
alinean juntos, con una distancia común que se aumenta cuando hace falta para evitar
obstáculos. Aplicar sustituye deliberadamente sus posiciones manuales en un solo paso de
deshacer. Las posiciones del identificador del cable, la geometría de los hilos, las
asignaciones de cable/conductor y las demás páginas no cambian. Si no se encuentra una
colocación libre, cambie las opciones o coloque los textos uno a uno. Las posiciones
guardadas sobreviven a guardar/reabrir y usan la misma ruta de dibujo para la
exportación SVG/PDF.

Para renombrar un cable, haga clic derecho en su línea de definición o en su texto y
elija **Renombrar cable…**. La misma acción está en el navegador de cables y en las
propiedades que se abren con F2 o un doble clic. El diálogo selecciona el identificador
completo: escriba el identificador nuevo y pulse Enter, o pulse Escape para cancelar.
Las referencias en todas las páginas siguen al cambio de nombre, que se puede deshacer
en un solo paso. Los identificadores duplicados y los cambios en páginas liberadas se
rechazan. Los proyectos compartidos adquieren los bloqueos del proyecto y de las páginas
afectadas antes de aplicar el cambio. Cancelar libera solo los bloqueos recién
solicitados por el diálogo, una vez terminada su solicitud; los bloqueos que protegen
otras ediciones locales permanecen.
La acción está también en *Conexiones › Cables*. La automatización puede usar
`rename_cable` con `cable` (identificador completo actual) y `tag` (identificador
completo nuevo).
Se admiten servidores de proyectos más antiguos: si falta el punto de acceso de
instantánea de sesión, el editor combina la instantánea antigua con el estado de
bloqueos de la sesión en la misma revisión. Una revisión más reciente durante la carga
se reintenta en lugar de mezclar estados.

Al dibujar una definición de cable se previsualizan los hilos cruzados y los conductores
libres. Sus propiedades muestran los recuentos de asignados/sin asignar y el orden de
asignación, que empieza en el primer punto de la línea. Invertir la línea invierte el
orden para los conductores libres; las asignaciones existentes conservan su conductor.
Los conductores ya usados en otro lugar del proyecto no están disponibles. El texto del
cable (por ejemplo `4x1.5`) describe el cable introducido, no el número de cruces.

Si hay demasiado pocos conductores libres o un hilo cruzado ya tiene una asignación en
conflicto, **no se asigna ninguno de los hilos pendientes**. La línea permanece en el
plano con una advertencia de la comprobación y una indicación de corrección en sus
propiedades. Edite la lista de conductores o seleccione otro cable, y después elija
**Asignar los cables cruzados**. Las asignaciones existentes deben cambiarse
explícitamente en las propiedades del hilo; nunca se sobrescribe otro cable en silencio.
La lista física de cable/conductores nunca se amplía automáticamente para hacer
desaparecer una discrepancia.

Cuando la creación de un cable nuevo queda bloqueada por una asignación en conflicto,
solo se conserva la línea de definición: no se crea ningún cable sin usar. Seleccione un
cable en sus propiedades después de corregir el conflicto. Una designación de conductor
importada sin cable es también un conflicto; bórrela o cámbiela explícitamente en las
propiedades del hilo. El botón **Asignar los cables cruzados** desactivado explica las
carencias y los conflictos al pasar el puntero. Las vistas previas interactivas
reutilizan el índice de asignaciones de la sesión; al aplicar se comprueba siempre de
nuevo el proyecto actual.

La automatización usa `preview_cable_definition` con `page`, dos `points` y un `cable`
opcional para una vista previa de solo lectura. `apply_cable_definition` toma `page` y
el `id` de la definición, y devuelve `changed` además de su `assignment` resultante.
`add_cable_definition` conserva sus campos de respuesta existentes y añade `assignment`,
con los recuentos, los conductores libres, los conflictos y los candidatos ordenados de
hilo/conductor.

Un punto de definición de conexión sobre un hilo fija
el número, el color y la sección de toda la conexión y el conductor de su hilo; una
línea de definición de cable trazada sobre hilos los convierte en conductores de un
cable (un cable nuevo con conductores numerados, o uno elegido). Un punto se queda en su
tramo del hilo cuando el hilo se mueve, se estira, se curva, se vuelve a trazar, se divide por un
símbolo insertado o se une con un hilo alineado. El número se lee del punto, así que se
mantiene con estos cambios; un número escrito para la conexión pasa también al punto, y los
números automáticos que sustituyen a los puestos a mano los quitan de los puntos. Los
hilos no llevan número: numerar una conexión sin punto coloca uno para su número, dibujado
solo como número de hilo y movido con su hilo, y los números de hilo de un proyecto más
antiguo pasan a esos puntos al abrirlo. Cuando dos puntos de una conexión dan valores
distintos, como tras unir dos hilos, cuenta el punto más cercano al origen de la conexión;
la comprobación *Puntos de definición contradictorios* (`conflicting_definition_points`)
notifica la conexión una vez. Las propiedades del hilo muestran de dónde vienen el número y los valores
de los puntos. Un
punto colocado sin línea con el comando `place_definition_point` planifica una conexión
entre dos puntos de conexión antes de dibujarla; el comando `list_connections` la lista con
los valores del punto. Una vez dibujada la conexión, la comprobación
notifica el punto planificado, que ya no lee. La
comprobación notifica las líneas de cables desconocidos; la
comprobación *Puntos de definición sin línea* (`orphan_definition_point`) notifica los
puntos situados junto a los hilos.

## Símbolos de conexión: piezas en T, esquinas, cruces y puentes

Tres dispositivos en un mismo potencial se pueden cablear como A–B y A–C o como A–B y
B–C; la lista de redes por sí sola no puede distinguirlos. Una **pieza en T**
(*Insertar › Conexiones › Pieza en T*, colocada donde se encuentran tres hilos) guarda
esta elección con el proyecto, en el espíritu de los símbolos de conexión de EPLAN: sus
tres conexiones son el tronco (la dirección de la pieza: izquierda, derecha, arriba o
abajo) y los dos brazos de la barra que lo cruza. Cuatro variantes por dirección
nombran la conexión de *origen* y el orden de los dos *destinos*:

| Variante | Origen | Primer destino | Segundo destino |
| --- | --- | --- | --- |
| 1 | brazo izquierdo / superior | el otro brazo (en línea recta) | el tronco |
| 2 | brazo derecho / inferior | el otro brazo (en línea recta) | el tronco |
| 3 | tronco | brazo izquierdo / superior | brazo derecho / inferior |
| 4 | tronco | brazo derecho / inferior | brazo izquierdo / superior |

Los dos hilos físicos de la conexión van del dispositivo del origen al dispositivo del
primer destino y al dispositivo del segundo destino. El dispositivo de una conexión de
la pieza es el primer punto de conexión a lo largo de su hilo, también a través de
puntos de interrupción; donde el hilo llega a otra pieza en T, esta transmite sus
destinos (cuando el hilo entra por su origen) o su origen. La lista de conexiones, los
diagramas de conexiones, el cableado del armario, los mazos y cualquier otro consumidor
de las conexiones usan este resultado. Las conexiones sin pieza en T conservan el orden
del esquema como antes, y una pieza que no encaja con sus hilos (no hay tres hilos, no
hay uno en su dirección, hay un punto de conexión en el sitio) se ignora y la notifica
la comprobación *Símbolos de conexión*, al igual que dos símbolos en un mismo punto y
una conexión cuyos símbolos la cablean en bucle (más hilos de los que necesitan sus
dispositivos, p. ej. los orígenes de dos piezas en T enfrentados a través de un hilo).

El símbolo es una diagonal corta del origen al segundo destino (el primer destino está
en línea recta): el hilo hacia el segundo destino se dobla hacia la diagonal en lugar de
empezar en el punto de la pieza en T, en su propio color, de modo que la derivación se
lee de un vistazo; *Representación › Punto* dibuja en su lugar el punto de conexión
habitual y conserva el encaminamiento. El panel de propiedades muestra las cuatro
variantes como vistas previas con los destinos numerados, la dirección y los hilos de la
conexión. Girar o reflejar el dibujo gira la pieza con sus hilos. Los símbolos de
conexión siguen a sus hilos: cuando un dispositivo o una bajada se mueve a lo largo de
la barra, la pieza en T se desliza con la bajada; cuando se mueve la barra, sus bajadas
se estiran y la pieza se queda en ella; cuando se mueve todo el nodo, la pieza se mueve
con él.

Mientras está activa una herramienta de símbolo de conexión, el panel Propiedades (que
la herramienta vuelve a mostrar si estaba cerrado) contiene los encaminamientos del
siguiente símbolo para elegir, Tab los recorre y R (Girar) gira el símbolo. Un símbolo
recién colocado no queda seleccionado, de modo que estas elecciones solo afectan a los
símbolos aún por colocar; uno colocado se cambia seleccionándolo. Una pieza en T o una
esquina gira hacia los hilos que ya están en su punto (sobre un hilo que lo atraviesa,
transversal a él) y, con la *Autoconexión* activada, hacia el mayor número de puntos de
conexión que tiene enfrente; la vista previa muestra los hilos que recibirá. El
encaminamiento elegido se mantiene, y donde varias direcciones sirven igual, vale la
dirección de R.

Una **esquina** (*Insertar › Conexiones › Esquina*) es el segundo símbolo de conexión:
dos hilos que se encuentran en ángulo recto, con cuatro orientaciones (Tab o R elige la
siguiente mientras se coloca).
No cambia ningún encaminamiento; su utilidad es el cableado automático: con
*Autoconexión* activada, colocar una esquina (o una pieza en T) dibuja hilos desde los
puntos de conexión que miran en línea recta a sus brazos libres (también desde una pieza
en T sobre un hilo que pasa por ella), y un símbolo colocado o movido de modo que un
punto de conexión mire a un brazo libre se cablea a él. Así, una esquina en el punto de
encuentro de dos conexiones las cablea ambas. Una esquina que encaja con sus hilos se
dibuja como nada más que el codo; una sin sus dos hilos muestra sus brazos en el color
de error y la notifica la comprobación.

Un **cruce** (*Insertar › Conexiones › Cruce*) conecta los dos hilos que se cruzan en su
punto, que sin él quedan sin conectar. Son dos piezas en T unidas: cada extremo de su
línea recta (vertical u horizontal) se cablea primero en línea recta al otro extremo y
después, en transversal, a un brazo; las dos variantes deciden qué extremo toma el brazo
izquierdo / superior. En el ejemplo de EPLAN, un cruce vertical de la variante 2 lleva
una conexión desde arriba primero hacia abajo y después a la izquierda, y una desde
abajo primero hacia arriba y después a la derecha. Un **puente** (*Insertar ›
Conexiones › Puente*) tiene también cuatro hilos y es una estrella desde el lado por el
que llega la conexión hacia los otros tres: primero el lado opuesto, después el
izquierdo o superior, después el derecho o inferior. Ambos se pueden dibujar como un
punto, conservan entonces su encaminamiento, y giran con el dibujo. Cada símbolo es una
lista de vínculos entre sus brazos; donde un hilo llega a otro símbolo, ese símbolo
transmite los dispositivos de los brazos vinculados con aquel por el que entra el hilo.

Comandos: `add_t_junction` (la dirección se toma de los hilos que hay allí cuando no se
indica), `add_corner` (los brazos, de los hilos que hay allí, p. ej. `down left`),
`add_crossing` (`line` vertical u horizontal, `variant` 1 o 2), `add_bridge`
(`direction` por la que llega la conexión), todos con `autoconnect` para dibujar los
hilos hacia los puntos de conexión enfrentados, `update_connection_symbol`,
`list_connection_symbols` (tipo, encaminamiento, vínculos y los hilos de cada uno).
`autoconnect` admite también los identificadores de símbolos de conexión.

## Origen y destino

Cada conexión va de un origen a un destino: el *De* y el *A* de la lista de
conexiones, la lista de hilos de fabricación con las terminaciones de ambos extremos y
`list_connections`. Gana la primera regla que decide:

1. **Intercambio:** *Intercambiar origen y destino* en un hilo (su menú contextual o
   *Conexiones › Origen y destino*, `exchange_connection_ends --from -K1:13 --to -X1:3`)
   invierte esa única conexión en un paso de deshacer. Las terminaciones y los demás datos
   de cada extremo se quedan en su punto de conexión y cambian así de columna con él.
2. **Preselección:** un punto de conexión de una función colocada puede fijarse como
   *Origen* o *Destino* (*Origen o destino* en sus propiedades, `set_connection_point_end`);
   dos extremos con la misma preselección dejan la decisión a la regla siguiente.
3. **El dibujo:** las uniones en T orientadas, los destinos de hilos dibujados y los cables
   de una página con un cable por conexión nombran su origen.
4. **Opción del proyecto** (*Conexiones › Cruces de cables…*, *Origen y destino de las
   conexiones*, `wire_settings --source_by`): *Por colocación* (por defecto, el extremo
   colocado primero: página, luego de izquierda a derecha, de arriba abajo) o *Por orden de
   identificación* (el extremo cuya identificación con sus identificadores de estructura va
   primero, después el punto de conexión, de modo que dos funciones den el mismo origen
   dondequiera y cuandoquiera que se dibujen). Los extremos sin identificación conservan la
   colocación.

## Números de hilo

Un número por conexión (todos sus segmentos de hilo; los dos lados de un
borne son conexiones distintas). Numeración automática: secuencial, página/columna
(`3.4.1`) o por nombre de potencial (`L1`, `+24V`), con prefijo y valor inicial; los
números fijados a mano se conservan. Se muestran en el esquema, en la lista de
conexiones y en la lista de hilos del armario; comprobaciones de números en conflicto y
duplicados. Un proyecto con números de conexión se escribe en el formato de archivo 11,
que la versión 0.1.6 y las anteriores no abren.

Para hilos precortados, el proyecto puede numerar en su lugar cada hilo (*Un número
por hilo* en la numeración de hilos, `set_wire_numbering --per wire`): una conexión se
divide en sus hilos tal como están dibujados entre los puntos de conexión de los
aparatos, de modo que una conexión puenteada de A por B a C recibe dos números, uno
para A–B y otro para B–C. Las esquinas y las piezas en T no dividen un hilo, ni
tampoco los puntos de interrupción (el hilo sigue en otra página). La lista de hilos
toma el número del hilo entre sus dos puntos de conexión, y un número escrito en las
propiedades de un hilo o fijado por un punto de definición de conexión vale solo para
ese hilo.

## Numeración

**Numeración** (en el espíritu de la numeración offline de EPLAN): *Dispositivos ›
Numeración de dispositivos…* renumera los identificadores de dispositivo por estructura
y letra identificativa en el orden del esquema (página, columna, de arriba abajo) según
un formato: `{letter}{n}` (`-K1`),
`{letter}{page}.{n}` (`-K3.1`), `{letter}{page}{column}` (`-K34`) o el estilo NFPA
`{page}{column}{letter}` (`-34K`), con valor inicial, paso, letras y ámbito, y una
vista previa de los identificadores nuevos; todo lo que remite a un identificador lo
sigue (artículos, regletas, conectores, datos de PLC, diseño del armario, mazos); los
identificadores de los dispositivos que no están colocados (lista de dispositivos,
diseño del armario) no se dan a otros. *Inicio › Renumerar páginas…* numera las páginas
con inicio y paso, reiniciando por estructura y conservando las subpáginas (`3.a`;
*Inicio › Nueva página › Nueva subpágina* inserta `3.1`, `3.2`, … después de la página
actual). Las secciones de páginas contienen páginas y subsecciones como directorios
(*Inicio › Nueva sección*, arrastre páginas sobre ellas en el navegador *Páginas*); los
nombres de las páginas llevan los números de sección (`2.3.1`), siguen cuando una
sección se renumera o se mueve, y la renumeración cuenta por sección. *Propiedades de la sección* define lo que hay entre la sección y el número de página en los nombres de todas las secciones: `.` (`C.1`, el predeterminado), nada (`C1`) u otro carácter (`C-1`); una página movida a otra sección conserva su número (`C3` pasa a ser `D3`; `set_section_separator`). La numeración de
hilos recibe un esquema de *Formato* con marcadores de posición (`{page}`, `{column}`,
`{row}`, `{potential}`, `{kind}`, `{color}`, `{cross_section}`, el contador `{n}`
contado por cada valor del resto), dígitos y paso del contador, y tipos de potencial que
no reciben número (p. ej. PE). Comandos: `renumber_devices`, `renumber_pages`,
`set_wire_numbering`.

**Identificadores de los equipos nuevos**: *Dispositivos › Identificadores de los
equipos…* define cómo recibe su designación un dispositivo al colocarlo. Por defecto
recibe sus letras de código y el número siguiente de su estructura (`-K1`, `-K2`). Con
*Designar los nuevos dispositivos según un formato*, la designación sigue un formato
que puede nombrar el lugar del dispositivo: `{letter}{page:2}.{column}{row}` da
`-Q09.2B` a un interruptor automático en la página 9, columna 2, fila B (`{page:2}`
escribe al menos dos dígitos; `{column}` es la columna que muestra la franja, continuada
por el proyecto o la estructura cuando el marco numera así sus columnas). Se puede fijar un formato por letra de código, un
segundo dispositivo en el mismo lugar recibe `.2`, y con `{n}` el contador cuenta por
lugar. Los contactos y demás funciones de un dispositivo conservan su designación;
mover un dispositivo nunca la cambia, *Numeración de dispositivos…* parte del mismo
formato y vuelve a ajustar las designaciones a sus lugares. Un número ya asignado no se
vuelve a asignar, salvo que se elija *Rellenar los huecos de dispositivos borrados*;
cada designación asignada automáticamente queda marcada en el historial. Comandos:
`device_tags`, `next_device_tag`.
