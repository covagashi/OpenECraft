# Cálculo de iluminación

Calcular la luz de las luminarias en las salas de un plano: la iluminancia en el plano de trabajo como mapa, el campo de luminarias que necesita una sala y un informe de lo que cada sala pide y alcanza.

## Qué se calcula

El cálculo toma las salas tal como las tiene la [disposición](panel-layout.md): sus
plantas, alturas y paredes interiores, y las luminarias colocadas en ellas. Nada se
dibuja por segunda vez.

- **Luminarias**: los elementos de una sala cuyo artículo es una luminaria de la
  instalación del edificio. La del techo puede colgar bajo él y girarse; su luz es la
  distribución luminosa de su artículo
  ([distribuciones luminosas](#distribuciones-luminosas)).
- **Plano de trabajo**: la iluminancia se calcula en los puntos de una malla sobre el
  plano de trabajo de la sala, sin una franja a lo largo de las paredes. La distancia
  de los puntos sigue el tamaño de la sala (0,2 m en una sala de 1 m, 1 m en una de
  10 m).
- **Luz directa**: la luz de cada luminaria llega a cada punto según la ley de la
  inversa del cuadrado, con la intensidad que su distribución luminosa tiene en esa
  dirección; las paredes le hacen sombra.
- **Luz reflejada**: techo, paredes y suelo se dividen en parches que reenvían la luz
  que reciben, según su reflectancia, hasta que no queda nada por reenviar. Una pared
  interior mantiene la luz en su lado.
- **Mobiliario**: escritorios, estanterías, paredes de separación y máquinas son
  prismas que dan sombra y reflejan la luz; los armarios que están en una sala son
  prismas así sin dibujarse de nuevo. Un punto del plano de trabajo dentro de un prisma
  que lo atraviesa no forma parte del plano
  ([mobiliario y áreas de tarea](#mobiliario-y-áreas-de-tarea)).
- **Áreas de tarea**: rectángulos a una altura donde la luz se calcula en puntos
  propios y debe alcanzar lo que se hace allí.
- **Deslumbramiento**: el índice de deslumbramiento unificado (UGR) de las luminarias,
  en los ojos de los observadores de una sala o en asientos supuestos
  ([deslumbramiento](#deslumbramiento)).
- **Luz diurna**: una escena propia, el factor de luz diurna: lo que un cielo cubierto
  da al plano de trabajo a través de las ventanas, con las luminarias apagadas; y las
  salas con sus luminarias y la luz diurna juntas.
- **Sol y cielo en un momento**: la luz diurna en lux un día, a una hora y bajo un
  cielo despejado, parcialmente nublado o cubierto, con el sol donde lo sitúa el lugar
  de la parcela y las manchas de sol que proyecta.
- **Persianas**: una ventana tiene una persiana de tejido o de lamas, bajada tanto como
  lo esté; en un momento quita el sol y el cielo a la parte que cubre y dispersa en la
  sala lo que deja pasar.
- **Un año meteorológico**: la luz diurna de una sala en cada hora de un año en su
  lugar: la autonomía de luz diurna, las horas demasiado oscuras y demasiado claras y
  las horas de sol.
- **Resultado**: la iluminancia mantenida en promedio, en el punto más oscuro y en el
  más claro, la uniformidad (punto más oscuro entre el promedio), la iluminancia de las
  paredes y del techo, el flujo luminoso, la potencia y la potencia por superficie.

El resultado es una ayuda de planificación, no una verificación según una norma: la
iluminancia mantenida de la sala con su mobiliario, sin luz natural.

## Distribuciones luminosas

Un artículo toma la distribución luminosa que publica su fabricante, como archivo
EULUMDAT (`.ldt`) o IES (`.ies`), en la pestaña *Gráficos* del
[editor de artículos](parts.md), que la muestra como diagrama polar con su flujo
luminoso. Se guarda con el artículo, en el proyecto y en el servidor de artículos. Las
luminarias genéricas del catálogo tienen una.

| El artículo tiene | El cálculo usa |
| --- | --- |
| Una distribución luminosa | Las intensidades del archivo, giradas con la luminaria |
| Solo un flujo luminoso (`Luminous flux: 3600 lm` en sus datos técnicos) | Una superficie mate que ilumina hacia abajo con ese flujo; los resultados la nombran como estimada |
| Ninguno de los dos | Nada: la luminaria queda a oscuras, y la comprobación la nombra |

## Las entradas de una sala

| Entrada | Significado | Valor predeterminado |
| --- | --- | --- |
| *Uso* | Para qué sirve la sala: oficina, sala de reuniones, pasillo, taller, salón y otros, cada uno con la iluminancia y la uniformidad que pide (`list_lighting_uses`) | Ninguno |
| *Iluminancia requerida*, *Uniformidad requerida* | Los valores introducidos van antes que los del uso | Los del uso |
| *Plano de trabajo* | Altura sobre el suelo | 750 mm |
| *Zona perimetral* | Franja a lo largo de las paredes que no forma parte del plano de trabajo | 500 mm |
| Reflectancias | Del techo, de las paredes y del suelo | 0,7, 0,5, 0,2 |
| *Factor de mantenimiento* | La parte de la luz que queda con lámparas envejecidas y superficies sucias | 0,8 |
| *Límite del índice de deslumbramiento* | Índice de deslumbramiento (UGR) máximo admitido, de 10 a 40 | El del uso |

Los valores de los usos son los publicados habitualmente a partir de EN 12464-1 para
los lugares de trabajo (una oficina 500 lx con una uniformidad de 0,6, un pasillo
100 lx con 0,4) y valores orientativos habituales para las viviendas.

Los usos de los lugares de trabajo nombran también el índice de deslumbramiento máximo
admitido (una oficina UGR 19, un pasillo UGR 28).

## Mobiliario y áreas de tarea

*Iluminación › Mobiliario* coloca un mueble en la sala elegida; *Datos de iluminación*
ofrece lo mismo en *Mobiliario y áreas de tarea*.

| Tipo | Ancho × profundidad × altura | Reflectancia |
| --- | --- | --- |
| *Escritorio* (`desk`) | 1600 × 800 × 750 mm | 0,5 |
| *Estantería* (`shelf`) | 1000 × 400 × 2000 mm | 0,5 |
| *Pared de separación* (`partition`) | 1600 × 60 × 1600 mm | 0,5 |
| *Máquina* (`machine`) | 2000 × 1000 × 1800 mm | 0,3 |

Un mueble es un prisma. Su nombre, posición, giro, tamaño, altura sobre el suelo (una
estantería en una pared) y reflectancia se ajustan en *Datos de iluminación*, y se
arrastra a su sitio en la vista de iluminación. Da sombra a la luz de las luminarias y
a la que reflejan las superficies, y sus caras reflejan luz ellas mismas.

*Iluminación › Área de tarea* añade un área de tarea: un rectángulo donde la luz se
calcula en puntos propios. Con un mueble elegido queda sobre su parte superior y se
mueve, gira y sube con él. Un área de tarea debe alcanzar la iluminancia y la
uniformidad de su uso, o valores introducidos, o los de su sala. La franja de 500 mm
alrededor debe alcanzar el escalón inferior, con una uniformidad de 0,4.

| Área de tarea | Franja alrededor |
| --- | --- |
| 750 lx y más | 500 lx |
| 500 lx | 300 lx |
| 300 lx | 200 lx |
| 200 lx | 150 lx |
| Menos | El mismo valor |

Un clic en lo elegido elige lo que hay debajo: el escritorio bajo su área de tarea.
*Eliminar* quita de su sala el mueble o el área de tarea elegidos.

## Deslumbramiento

El deslumbramiento de las luminarias se evalúa con el índice de deslumbramiento
unificado (UGR, CIE 117): la luminancia de cada luminaria tal como la ve un observador,
su tamaño en el campo visual y cuánto se aparta de la línea de visión (índice de
posición de Guth), frente a la luminancia del fondo que la luz reflejada de la sala da
a los ojos.

*Iluminación › Observador* coloca un observador en la sala elegida: una posición, la
altura de los ojos (1200 mm sentado, 1700 mm de pie) y la dirección de la mirada,
ajustadas en *Datos de iluminación* y arrastradas en la vista de iluminación, que
escribe el índice debajo de cada observador. Una sala sin observadores se evalúa en
asientos supuestos: sobre una retícula de 1,5 m, sentado, mirando a lo largo de ambos
ejes de la sala. *Iluminación › Deslumbramiento* los muestra, cada uno mirando hacia
donde las luminarias deslumbran más. El índice de una sala es el de su peor asiento;
debe respetar el límite del uso, o el *Límite del índice de deslumbramiento* escrito
para la sala.

| Qué | Cómo cuenta |
| --- | --- |
| Luminancia de una luminaria | Su intensidad hacia los ojos entre la superficie luminosa vista desde allí, en estado nuevo: sin el factor de mantenimiento |
| Una luminaria larga o cercana | Parte por parte |
| Una luminaria detrás de mobiliario o de una pared | Nada |
| Campo visual | Las luminarias delante y por encima de los ojos, tan al lado y tan arriba como llega el índice de posición |
| Fondo | La luz que las superficies reflejan hacia los ojos, en la dirección de la mirada |

| Una sala no se evalúa cuando | Por qué |
| --- | --- |
| Una luminaria no tiene distribución luminosa o superficie luminosa: una calculada a partir de su flujo luminoso, una que queda a oscuras, una en una pared | No se conoce su luminancia |
| Una superficie luminosa es inferior a 0,005 m² o superior a 1,5 m² | El índice no está pensado para tales fuentes |
| Una luminaria envía menos de una décima parte de su luz hacia abajo | La luz a través del techo no se evalúa así |
| No se refleja luz hacia los ojos | No hay fondo con el que comparar las luminarias |

El índice es una ayuda de planificación como la iluminancia: calculado para las
posiciones y direcciones dadas, no tomado de la tabla de un fabricante.

## Alumbrado de emergencia

Cuando falla la red, solo las luminarias que lucen en funcionamiento de emergencia
iluminan las salas. El cálculo toma lo que dan directamente sobre el suelo, 20 mm por
encima y sin la luz que reflejan las superficies, y lo compara con lo exigido:

| Dónde | Exigido | Calculado en |
| --- | --- | --- |
| Ruta de evacuación | 1 lx en su eje y 0.5 lx en su banda central, con la mitad del ancho de la ruta; el punto más claro como máximo 40 veces el más oscuro | Puntos cada 250 mm a lo largo de la ruta, sala por sala |
| Zona antipánico | 0.5 lx en el suelo menos un borde de 500 mm; el punto más claro como máximo 40 veces el más oscuro | Los puntos de la sala |
| Área de tarea de alto riesgo | Una décima parte de la iluminancia de su uso, al menos 15 lx, con una uniformidad de 0.1 | Los puntos del área de tarea |

Los valores son los publicados habitualmente. El resultado es una ayuda de
planificación, no una verificación según una norma.

| Una luminaria luce en funcionamiento de emergencia cuando | Con |
| --- | --- |
| Su artículo tiene `Emergency luminous flux: 250 lm` o `Emergency luminous flux: 10 %` en sus datos técnicos | Ese flujo luminoso, o esa parte del suyo |
| Tiene un *Kit de emergencia* en *Datos de iluminación* | El flujo luminoso escrito allí, diga lo que diga su artículo |

Una luminaria de emergencia, una luminaria cuyo símbolo de plano es la luminaria de
emergencia, está apagada mientras hay red y no cuenta en el cálculo habitual. Una
luminaria con un kit de emergencia cuenta en ambos.

*Iluminación › Ruta de evacuación* añade una ruta al nivel de la sala elegida, del
centro de la sala a su puerta. Elegida en la vista de iluminación muestra sus puntos:
se arrastran, un doble clic sobre la ruta añade uno, y *Datos de iluminación* tiene su
nombre, su ancho (de 500 a 2000 mm) y sus puntos. Una ruta lleva a través de salas y
puertas hasta su salida, su último punto. Debe haber una luminaria de emergencia a
menos de 2 m de la salida, de cada giro y de cada puerta que la ruta atraviesa; la
vista marca los lugares que no la tienen y el punto más oscuro de una ruta que no
alcanza lo exigido.

*Zona antipánico* entre las entradas de una sala y *Área de tarea de alto riesgo* en el
formulario de un área de tarea exigen sus valores. *Iluminación › Emergencia* muestra
las salas en funcionamiento de emergencia, en una escala propia de 0.2 a 100 lx.

## Luz diurna

De día, las salas reciben su luz por sus ventanas. La escena *Factor de luz diurna*
calcula lo que un cielo cubierto da al plano de trabajo, con las luminarias apagadas,
en porcentaje de la luz en campo abierto bajo el mismo cielo: el factor de luz diurna.
No depende del lugar, de la hora ni de la orientación de las ventanas.

- La luz diurna entra por las ventanas de las paredes exteriores de una sala y por las
  ventanas de tejado que hay sobre ella. Una ventana en una pared hacia otra sala del
  mismo nivel no deja entrar ninguna.
- Un punto recibe la luz de la parte del cielo que ve a través de cada ventana, la luz
  que devuelve el suelo exterior (refleja 0,2 de lo que recibe) y la luz que reflejan
  el techo, las paredes, el suelo y el mobiliario. El mobiliario da sombra a las
  ventanas.
- El vidrio refleja menos que la pared en la que está, de día y bajo las luminarias.
- El hueco de una ventana es tan profundo como gruesas son las paredes exteriores de
  su sala, 300 mm sin valor (*Paredes exteriores* entre las entradas de la sala); una
  ventana de tejado es tan profunda como grueso es su tejado. Un hueco profundo oculta
  parte del cielo a los puntos que están a su lado.
- Los edificios de la parcela rodean la sala: las paredes exteriores y las caras
  superiores de las otras salas y los tejados con sus aleros, también los de su propio
  edificio. Ocultan el cielo y devuelven 0,3 de la luz que reciben, y el suelo a su pie
  es más oscuro.

| Una ventana deja pasar | De dónde |
| --- | --- |
| La transmitancia luminosa de su vidrio, 0,7 sin valor | *Datos de iluminación* de su sala, o `Light transmittance: 80 %` en los datos técnicos de su artículo |
| Menos la parte de su marco y sus travesaños, 0,3 sin valor | *Datos de iluminación*, o `Frame share: 20 %` en los datos técnicos de su artículo |
| Menos la suciedad del vidrio, 0,9 sin valor | *Suciedad del vidrio* entre las entradas de la sala |

Una sala exige el factor de luz diurna de su uso – 2 % donde se trabaja, 1,5 % en una
sala de estar, 1 % en un dormitorio, ninguno en pasillos y almacenes – o el escrito
como *Factor de luz diurna* entre sus entradas. Lo tiene cuando la mitad del plano de
trabajo lo alcanza: cuenta la mediana, no la media, que una franja clara junto a las
ventanas eleva.

La parcela puede decir lo que da el cielo en su lugar: la *Mediana de la iluminancia
exterior*, la iluminancia bajo el cielo abierto que alcanza la mitad de las horas de
luz diurna de un año, según los datos climáticos del lugar. Una sala cuyo uso requiere
luz diurna exige entonces el factor de luz diurna que da 300 lx con ella – 2,2 % con
13 900 lx – y un factor de luz diurna escrito para la sala se mantiene.

Los árboles, los edificios fuera de la parcela y el terreno a su alrededor no forman
parte del cálculo. Los valores exigidos son los publicados habitualmente. El resultado
es una ayuda de planificación, no una verificación según una norma.

*Iluminación › Factor de luz diurna* muestra las salas de día, en una escala propia
de 0.2 a 20 %.

*Iluminación › Con luz diurna* muestra las salas con sus luminarias y la luz diurna
juntas: la iluminancia de las luminarias y, en cada punto, su factor de luz diurna de
la *Iluminancia exterior* de la parcela, 10 000 lx bajo un cielo cubierto sin valor. El
índice de deslumbramiento y las áreas de tarea siguen siendo los de las luminarias
solas y no se muestran en esta escena.

*Iluminación › En un momento* muestra las salas de día en un momento: un día del año,
una hora y un cielo, en lux en una escala propia hasta 50 000 lx. El sol está donde lo
sitúan el lugar y el momento – la latitud, la longitud y el norte del punto de
referencia de la parcela (*Punto de referencia*) – y entra por las ventanas como un
haz: las manchas de sol en el suelo y las paredes se contornean en el plano y en 3D, y
los lados de las aberturas, los edificios y los tejados de la parcela les dan sombra.

- *Iluminación › Momento* define el mes, el día, la hora – un deslizador a lo largo del
  día – y el cielo, y dice a qué altura está el sol, en qué dirección y cuándo sale y
  se pone. Los relojes van en el huso horario de la longitud; con *Introducido* se
  introduce lo que adelantan al UTC, incluido el horario de verano.
- El cielo es despejado, parcialmente nublado o cubierto: los cielos generales
  normalizados CIE 12 y 7 y el cielo cubierto normalizado, tan luminosos como los da
  la disponibilidad de luz diurna de la IES para la altura del sol. Un cielo despejado
  es más luminoso alrededor del sol.
- El vidrio deja pasar menos luz cuanto más rasante llega; el suelo y las caras
  exteriores devuelven lo que el sol y el cielo les dan.
- *Datos de iluminación* dice de la sala elegida lo que tiene en ese momento y durante
  cuántas horas de ese día entra el sol en ella; la hoja de la sala en el informe
  lleva una nota de ello en cuanto se ha definido el momento.

Sin latitud ni longitud no se puede situar el sol: la escena queda vacía, y la
comprobación *Luz diurna* lo dice en cuanto se ha definido el momento. Las manchas se
contornean tal como las proyectan las ventanas: el mobiliario de la sala no las
recorta. La bruma de un lugar, las nubes que pasan y el tiempo de un año no forman
parte de un momento.

Una ventana que da al cielo puede tener una **persiana**: *Datos de iluminación* lista
bajo *Persianas* las ventanas de la sala elegida, cada una con una persiana habitual
para elegir – un tejido screen, un estor enrollable translúcido, un estor opaco, una
persiana veneciana con lamas de 25 mm, una persiana graduable con lamas de 80 mm – y
sus valores, e *Iluminación › Persianas* da una a todas las ventanas de la sala, las
baja del todo o a la mitad, las sube o las quita.

- Una persiana se baja desde el borde superior de su ventana una parte de su altura;
  la parte de debajo queda abierta.
- Un *tejido* deja pasar una parte de la luz (*Transmitancia*); la parte que son
  *Aberturas* sigue recta, y el sol con ella, el resto se dispersa, la mitad hacia
  arriba y la mitad hacia abajo.
- Las *lamas* tienen una anchura, una separación, una *Inclinación* – 0° planas, 90°
  cerradas con el borde exterior hacia abajo – y una *Reflectancia*. La luz que pasa
  entre dos lamas sigue recta: unas lamas planas de 25 mm separadas 20 mm dejan pasar
  el sol por debajo de 39° y nada por encima. Lo que una lama detiene lo refleja,
  hacia la lama de arriba o de abajo y de ahí a la sala: el sol que viene de arriba
  sube al techo.
- Las manchas de sol terminan donde empieza una persiana que no deja pasar el sol, y
  las persianas bajadas se dibujan a lo largo de sus ventanas en el plano y delante de
  ellas en 3D.

Las persianas pertenecen a la luz diurna en un momento y a lo largo de un año: el
factor de luz diurna, las salas con sus luminarias y la luz diurna juntas y las horas
de sol son los de las ventanas sin ellas. Una persiana se toma como situada en la cara
interior de su ventana, esté del lado del vidrio que esté, y las lamas curvadas o
perforadas no se distinguen de las planas.

El **deslumbramiento de las ventanas** se evalúa en el momento de la parcela y a lo largo
del año, en los observadores de una sala o, sin ellos, en sus puestos supuestos – estos
miran a lo largo de los dos ejes de la sala, en ambos sentidos – y cuenta la dirección
de vista más desfavorable. La medida es la probabilidad de deslumbramiento por luz
diurna (DGP) de Wienold y Christoffersen: la parte de las personas a las que la vista
molesta, a partir de la iluminancia en los ojos y de la luminancia, el tamaño y el
lugar en el campo visual de cada fuente de deslumbramiento – los trozos de las ventanas
con el cielo, el suelo y lo que hay fuera detrás de ellos, una persiana que los cubre,
y el sol donde se ve.

- *Datos de iluminación* da la probabilidad en el puesto más desfavorable de la sala en
  el momento, y la de un observador, con cómo se percibe: *imperceptible* hasta 0,35,
  *perceptible* hasta 0,40, *molesto* hasta 0,45, *intolerable* por encima. La vista de
  iluminación la escribe bajo cada observador, y la hoja de la sala en el informe tiene
  una nota de ella.
- A lo largo del año cuenta, en cada puesto, la parte de las horas de uso con
  deslumbramiento molesto – una probabilidad por encima de 0,40. La probabilidad de una
  hora viene de la iluminancia en los ojos sola (la forma simplificada de los mismos
  autores) o, donde se ve el sol, con el sol como fuente de deslumbramiento.
- Una persiana bajada la reduce: a través de un tejido sin aberturas no se ve el sol, y
  llega menos luz a los ojos.

Como para las luminarias, las ventanas están nuevas, sin la suciedad del vidrio; las
superficies de la sala cuentan en la luz en los ojos pero no son fuentes de
deslumbramiento.

Un **año meteorológico** dice lo que la luz diurna da a una sala en todas sus horas de
uso. *Iluminación › Tiempo* y el panel *Luz diurna a lo largo del año* leen un archivo
meteorológico (EPW) del lugar – la radiación del sol y del cielo en cada una de las
8760 horas de un año – o, con *Días típicos*, componen para el lugar de la parcela un
año de días despejados, parcialmente nublados y cubiertos: suficiente para comparar
salas y ventanas cuando no hay ningún archivo a mano, no el tiempo del lugar. La
iluminancia que alcanza la mitad de las horas de luz del año pasa a ser la *Mediana de
la iluminancia exterior* de la parcela.

- El cielo de cada hora sigue al sol y a las nubes de esa hora (el cielo para todo
  tiempo de Perez). La sala se calcula una vez para cada una de las 145 zonas del
  cielo, y cada hora se compone a partir de ellas, con el sol donde está.
- La *Autonomía de luz diurna* es la parte de las horas de uso en que la luz diurna
  sola alcanza la iluminancia requerida: en cada punto del plano de trabajo como mapa
  (*Iluminación › Autonomía de luz diurna*), de media sobre el plano, y la parte del
  plano donde es al menos la mitad de las horas.
- Las horas de uso siguen el uso de la sala: una oficina de 8 a 18 h cinco días a la
  semana, un aula de 8 a 16 h, una zona de ventas de 9 a 20 h seis días.
- *Demasiado oscuro* y *Demasiado claro* son las partes de las horas de uso con menos
  de 100 lx y con más de 3000 lx de luz diurna en el plano de trabajo.
- *Iluminación › Horas de sol* muestra las horas del año en que el sol da en cada
  punto del plano de trabajo, con las persianas subidas.
- A lo largo del año las persianas de una sala están como ajustadas en las horas en
  que el sol da en su plano de trabajo, y subidas en las demás; con *Persianas a lo
  largo del año › Como ajustadas todo el año* en *Datos de iluminación* se quedan como
  ajustadas.
- El panel *Luz diurna a lo largo del año* lista las salas con estos valores y muestra
  cada hora del año de la sala elegida: los días de izquierda a derecha, las horas de
  cada uno de abajo arriba, en los colores de la iluminancia.
- *Deslumbramiento* en ese panel y *Horas con deslumbramiento de las ventanas* en *Datos
  de iluminación* dan la parte de las horas de uso con deslumbramiento molesto en el
  puesto con la mayor.

El año de una sala tarda unos segundos. Se calcula en segundo plano – en el navegador
paso a paso, con su progreso en el panel y en la barra de estado – y se queda hasta
que cambien la sala de día, sus persianas, su uso o el tiempo; las luminarias no lo
cambian. El informe no tiene filas del año: `calculate_daylight_year` da sus valores.

## El espacio de trabajo Iluminación

*Herramientas › Iluminación* abre el espacio de trabajo *Iluminación* con su pestaña
([interfaz de usuario](../user-interface.md)).

- La *Vista de iluminación* muestra las salas de un nivel con sus luminarias y la
  iluminancia como bandas de color, isolíneas y valores; *3D* muestra las salas con la
  iluminancia de sus techos, paredes y suelos. Una luminaria del techo se arrastra a
  su nueva posición y el mapa la sigue.
- *Datos de iluminación* contiene las entradas de la sala elegida, o la posición, la
  suspensión y el giro de la luminaria elegida.
- *Resultados de iluminación* lista las salas con lo requerido y lo alcanzado.
- El mobiliario y las áreas de tarea se dibujan en el plano y en 3D, y se eligen y
  arrastran como las luminarias; un área de tarea muestra su iluminancia media, y
  *Resultados de iluminación* lista las áreas de tarea bajo sus salas.
- Los observadores se dibujan en el plano con la dirección de su mirada y su índice de
  deslumbramiento, y en 3D a la altura de sus ojos; *Resultados de iluminación* tiene
  el índice de cada sala en la columna *UGR* y lista los observadores bajo sus salas.
- Las rutas de evacuación están sobre las salas de su nivel con su nombre, la
  iluminancia en su punto más oscuro y la mayor entre la menor; *Resultados de
  iluminación* lista las rutas de evacuación, las zonas antipánico y las áreas de tarea
  de alto riesgo bajo las salas.
- *Datos de iluminación* lista las ventanas de la sala elegida con su vidrio y su
  marco; *Resultados de iluminación* lista el factor de luz diurna de las salas que
  exigen uno bajo el alumbrado de emergencia. Sin nada elegido, *Datos de iluminación*
  contiene la luz diurna de la parcela: la *Iluminancia exterior* y la *Mediana de la
  iluminancia exterior*.
- *Luz diurna a lo largo del año* contiene el año meteorológico de la parcela y lista
  las salas con su autonomía de luz diurna, sus horas demasiado oscuras y demasiado
  claras y sus horas de sol; el grupo *Año* de la pestaña muestra los dos mapas del
  año y abre el panel.

Las salas se calculan en segundo plano cada vez que cambian.

## Un campo de luminarias

Con una sala elegida, *Datos de iluminación* ofrece las luminarias de techo bajo *Campo
de luminarias*. *Distribuir* coloca en el techo el campo regular más pequeño de la
luminaria elegida que alcanza la iluminancia requerida, en un solo paso de deshacer. El
número se halla calculando campos de filas y columnas, no a partir de una tabla. Las
luminarias que hay allí dejan sitio al campo, o se quedan y cuentan con *Conservar las
luminarias del techo*.

## Informe y exportación

| Salida | Dónde | Contenido |
| --- | --- | --- |
| Informe *Iluminación de las salas (iluminancia)* (`lighting`) | Panel *Informes*, una página de informe, `report` | Una fila por sala: uso, valores requeridos, iluminancia media y mínima, uniformidad, luminarias, flujo luminoso, potencia, potencia por superficie y si la sala alcanza lo que pide |
| Exportación *Informe de iluminación* como PDF (`lighting_report_pdf`) | *Archivo › Exportación*, `export` | Una página por sala: la planta con el mapa, sus valores y su leyenda, los resultados, las bases del cálculo, las luminarias con sus artículos y la nota de que es una ayuda de planificación |
| Exportación *Informe de iluminación* como SVG (`lighting_report`) | *Archivo › Exportación*, `export` | Las mismas hojas una debajo de otra en un solo dibujo |
| Exportación *Salas y luminarias para DIALux y Relux* como STF (`lighting_stf`) | *Archivo › Exportación*, `export` | Las salas con su contorno, altura, plano de trabajo, puertas y ventanas y las luminarias en su sitio, giradas como aquí; una sección por clase de luminaria con fabricante, número de pedido, tamaño, potencia y flujo luminoso |
| Exportación *Salas y luminarias para DIALux y Relux* como IFC (`lighting_ifc`) | *Archivo › Exportación*, `export` | IFC 2x3: los edificios con una planta por nivel, un espacio por sala con la iluminancia que pide, y las luminarias en sus salas con su tipo (fabricante, número de pedido, potencia, flujo luminoso) |

Ambas exportaciones del informe toman las salas que tienen luminarias o piden luz; la
opción `room` da la hoja de una sola sala.

Los dos archivos para DIALux y Relux llevan todas las salas y sus luminarias a otro
programa de iluminación, para que allí no se dibuje ninguna de las dos por segunda
vez; `lighting_stf` admite también la opción `room`. No nombran ninguna distribución
luminosa: el otro programa encuentra la luminaria por fabricante y número de pedido,
o su archivo LDT o IES se asigna allí. STF no tiene descripción pública; el archivo
contiene lo que escriben exportadores abiertos de este formato. El archivo IFC se
releyó con el lector IFC de FreeCAD. Ninguno de los dos archivos se ha abierto aún
en DIALux evo ni en ReluxDesktop.

El informe lista las áreas de tarea de una sala debajo de ella. La hoja de una sala las
presenta con lo que piden, lo que reciben, la media de la franja alrededor y si lo
alcanzan.

El informe tiene el índice de deslumbramiento de cada sala en la columna *UGR*; una
sala por encima de su límite no alcanza lo que pide. La hoja de una sala nombra el
índice y su límite, muestra los observadores con el suyo y dice cuándo la sala se
evalúa en asientos supuestos o por qué no se evalúa.

El informe lista las rutas de evacuación, las zonas antipánico y las áreas de tarea de
alto riesgo bajo las salas, cada una con lo que exige, la iluminancia en su punto más
oscuro y si lo alcanza. La hoja de una sala que es una zona antipánico o tiene un área
de tarea de alto riesgo dice en sus notas lo que conserva en funcionamiento de
emergencia.

El informe lista el factor de luz diurna de las salas que exigen uno bajo el alumbrado
de emergencia: de media, en el punto más oscuro y en la mitad del plano de trabajo, y
si la sala lo alcanza. La hoja de una sala así lo dice en sus notas.

## Comprobación

La comprobación *Iluminación: salas y luminarias* de la comprobación del proyecto
nombra, en cuanto una sala está preparada para el cálculo: un uso que no está en la
tabla, un plano de trabajo que no queda bajo el techo, luminarias fuera de la planta de
su sala, luminarias calculadas solo a partir de su flujo luminoso y luminarias que
quedan a oscuras.

La comprobación nombra también el mobiliario y las áreas de tarea cuyo centro está
fuera de la planta de su sala.

La comprobación nombra también los observadores que están fuera de la planta de su
sala.

La comprobación *Alumbrado de emergencia: rutas de evacuación, zonas antipánico y áreas
de tarea de alto riesgo* nombra una ruta de evacuación demasiado oscura en su eje o en
su banda central o demasiado desigual, una ruta que pasa fuera de las salas de su
nivel, una salida, un giro o una puerta sin luminaria de emergencia a menos de 2 m, una
zona antipánico demasiado oscura o demasiado desigual y un área de tarea de alto riesgo
que no conserva su luz.

La comprobación *Luz diurna: salas que requieren un factor de luz diurna* nombra una
sala con un factor de luz diurna escrito entre sus entradas que no tiene ninguna
ventana hacia el cielo o no lo alcanza en la mitad de su plano de trabajo. Lo que solo
exige un uso no da ninguna advertencia: el informe dice si se alcanza.

## Línea de comandos

Todo lo que hace el espacio de trabajo es un comando de la
[línea de comandos](../command-line.md) y del servidor MCP:

```bash
openecraft-cli new_project --example office_lighting --path office.oec
openecraft-cli list_lighting_uses -p office.oec
openecraft-cli set_room_lighting -p office.oec --room +MR1 --use meeting --plane 750
openecraft-cli import_photometry -p office.oec --path panel.ldt --part PRJ.PANEL-LED-600
openecraft-cli estimate_luminaires -p office.oec --room +MR1 --part PRJ.PANEL-LED-600
openecraft-cli arrange_luminaires -p office.oec --room +MR1 --part PRJ.PANEL-LED-600
openecraft-cli add_furniture -p office.oec --room +MR1 --kind shelf --x 4700 --z 2000 --angle 90
openecraft-cli add_task_area -p office.oec --room +MR1 --x 1000 --z 1000 --use office
openecraft-cli add_observer -p office.oec --room +MR1 --x 1000 --z 2000 --angle 0
openecraft-cli add_escape_route -p office.oec --room +MR1 --points "2500,2000 1500,0"
openecraft-cli calculate_emergency_lighting -p office.oec
openecraft-cli set_glazing -p office.oec --id 57 --transmittance 0.8 --frame 0.2
openecraft-cli set_blind -p office.oec --id 57 --preset venetian_25 --lowered 0.5
openecraft-cli calculate_daylight -p office.oec --room +MR1
openecraft-cli set_daylight -p office.oec --outside 8000 --median 13900
openecraft-cli calculate_with_daylight -p office.oec --room +MR1
openecraft-cli set_daylight -p office.oec --month 6 --day 21 --time 14.5 --sky clear
openecraft-cli sun_position -p office.oec
openecraft-cli calculate_daylight_at_moment -p office.oec --room +MR1
openecraft-cli import_weather -p office.oec --path berlin.epw
openecraft-cli set_weather -p office.oec --synthetic
openecraft-cli calculate_daylight_year -p office.oec --room +MR1
openecraft-cli calculate_lighting -p office.oec --room +MR1
openecraft-cli report -p office.oec --kind lighting --format csv
openecraft-cli export -p office.oec --format lighting_report_pdf --path lighting.pdf
openecraft-cli export -p office.oec --format lighting_report --options room=+MR1 --path meeting.svg
openecraft-cli export -p office.oec --format lighting_stf --path office.stf
openecraft-cli export -p office.oec --format lighting_ifc --path office.ifc
```

`list_lighting` lista las salas con sus entradas y luminarias, `set_luminaire` mueve,
cuelga o gira una luminaria, y `calculate_lighting` con `--points` da también el valor
en cada punto de la malla.

`add_furniture`, `set_furniture` y `delete_furniture` colocan mobiliario en una sala,
lo cambian y lo quitan, `add_task_area`, `set_task_area` y `delete_task_area` hacen lo
mismo con las áreas de tarea, y `calculate_lighting` da los valores de cada área de
tarea.

`add_observer`, `set_observer` y `delete_observer` colocan observadores en una sala,
los cambian y los quitan, `set_room_lighting` con `--ugr_limit` fija el límite de la
sala, y `calculate_lighting` da el índice de deslumbramiento de la sala con su límite,
su peor asiento y cada observador.

`add_escape_route`, `set_escape_route` y `delete_escape_route` añaden una ruta de
evacuación al nivel de una sala, la cambian y la quitan; `set_room_lighting` con
`--open_area`, `add_task_area` y `set_task_area` con `--high_risk` y `set_luminaire`
con `--emergency`, el flujo luminoso de un kit de emergencia, dicen lo que se exige y
lo que luce; `calculate_emergency_lighting` da las rutas y las salas con su luz en
funcionamiento de emergencia.

`calculate_daylight` da el factor de luz diurna de una sala o de todas las salas con
sus ventanas, con `--points` en cada punto de la cuadrícula; `set_glazing` define el
vidrio y el marco de una ventana por el id que muestra `list_lighting`, y
`set_room_lighting` con `--daylight_factor`, `--glass_dirt` y `--wall_thickness` lo que
la sala exige, la suciedad de su vidrio y el grosor de sus paredes exteriores.
`set_daylight` define la iluminancia exterior y la mediana de la iluminancia exterior
de la parcela, y `calculate_with_daylight` da las salas con sus luminarias y la luz
diurna juntas, con `--outside` con otra iluminancia exterior.

`set_daylight` con `--month`, `--day`, `--time`, `--sky` y `--zone` (o
`--zone_of_longitude`) define el momento de la parcela. `sun_position` dice dónde está
entonces el sol – o en un lugar, una fecha y una hora indicados –, con su salida y su
puesta, y `calculate_daylight_at_moment` da las salas en lux bajo el sol y el cielo
del momento, con sus manchas de sol, las horas de sol de ese día y el deslumbramiento de las
ventanas (`glare`: la probabilidad de deslumbramiento por luz diurna y su clase en el
puesto más desfavorable y en cada observador).

`set_blind` da a una ventana – con `--id` – o a cada ventana de una sala que da al
cielo – con `--room` – una persiana: una habitual con `--preset` (`screen`,
`roller_blind`, `blackout`, `venetian_25`, `louvres_80`) o una de `--kind fabric` con
`--transmittance` y `--openness` o de `--kind slats` con `--width`, `--spacing`,
`--angle` y `--reflectance`; `--lowered` dice cuánto está bajada, 0 a 1, y `--remove`
la quita. `list_lighting` muestra la persiana de cada ventana.

`import_weather` lee un archivo meteorológico (EPW) como año meteorológico de la
parcela; `set_weather` toma su texto (`--content`, `--file`), compone un año con
`--synthetic` – en `--latitude` y `--longitude`, o en el lugar de la parcela – o quita
el año con `--remove`. `calculate_daylight_year` da la autonomía de luz diurna, las
partes de las horas demasiado oscuras, útiles y demasiado claras, las horas de sol,
las horas con las persianas bajadas, la media de cada mes y la parte de las horas con
deslumbramiento de las ventanas (`glare`) de una sala o de todas las salas, con `--points` en cada punto de la cuadrícula; `set_room_lighting` con
`--blinds_fixed` deja las persianas de una sala como ajustadas todo el año.

## El ejemplo

El proyecto de ejemplo *19 · Iluminación de oficinas* (`office_lighting`) tiene una
oficina diáfana, un pasillo y una sala de reuniones en un nivel: paneles LED con su
propia distribución luminosa en las oficinas, downlights en el pasillo, cada sala con
el campo que *Distribuir* le da, el plano de instalación del nivel y el informe de las
salas como páginas.

La oficina está amueblada con dos bloques de escritorios y una estantería, la sala de
reuniones con su mesa; cada escritorio y la mesa son un área de tarea que alcanza lo
que pide su sala.

En cada escritorio de la oficina se sienta un observador que mira por encima de él.
Los paneles tienen una cubierta de prismas contra el deslumbramiento: el índice queda
por debajo de UGR 19, en los observadores de la oficina y en los asientos supuestos de
la sala de reuniones.

Cuando falla la red, kits de emergencia mantienen encendido uno de cada dos paneles de
la oficina con 300 lm y los downlights del pasillo con 150 lm. La oficina es una zona
antipánico, y una ruta de evacuación sale de ella por su puerta y sigue el pasillo
hasta la entrada; ambas alcanzan lo exigido.

De día, las ventanas de la oficina – una banda en una pared y una ventana en la pared
contigua – y de la sala de reuniones dan a la mitad de sus planos de trabajo más del
2,2 % que son 300 lx con los 13 900 lx escritos como mediana de la iluminancia exterior
de la parcela.

El edificio está en Berlín, con las ventanas de la oficina al sur. El momento de la
parcela es el 21 de marzo a las 10:00 bajo un cielo despejado: el sol entra en la
oficina y dibuja sus manchas en el suelo, y no entra en la sala de reuniones del lado
norte. Las tres ventanas al sur tienen persianas venecianas, bajadas a la mitad: las
manchas vienen solo de las mitades inferiores de las ventanas, y las lamas envían
parte del sol al techo.

La parcela tiene un año compuesto de días típicos en su lugar. A lo largo de él la luz
diurna sola da a la oficina los 500 lx que pide en aproximadamente el 60 % de sus
horas de uso, con las persianas bajadas en las horas en que el sol da en las mesas; la
sala de reuniones del lado norte los alcanza en aproximadamente el 40 %, y el sol
apenas entra en ella.

En el momento de la parcela el deslumbramiento de las ventanas sigue imperceptible en
las mesas de la oficina, con las persianas a media altura. A lo largo del año molesta
en la mesa más desfavorable en aproximadamente el 4 % de las horas de uso, con las
persianas bajadas en las horas de sol; en la sala de reuniones, que no tiene, el puesto
supuesto más cercano a la ventana, mirando hacia ella, lo tiene en aproximadamente el
16 %.
