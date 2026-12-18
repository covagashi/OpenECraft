# Revisiones, comentarios y gestión de cambios

Revisiones con páginas bloqueadas y cambios marcados, el flujo de aprobación, líneas base con comparación y fusión, comentarios y marcado en rojo, y solicitudes de cambio.

## Revisiones

Una revisión guarda una instantánea de todas las páginas y puede liberarlas (bloquearlas);
las páginas bloqueadas son de solo lectura. Los cambios desde la última revisión liberada
(símbolos, hilos, textos, gráficos, cotas, imágenes, definiciones de conexión y de cable,
piezas en T, regiones, páginas y sus propiedades añadidos / modificados / eliminados) se enumeran, se marcan en
las páginas con un triángulo de revisión y se recogen en el *Resumen de revisiones*; los
elementos modificados indican las propiedades modificadas con el valor antiguo y el nuevo
(`Device tag: -K1 › -K2; Position`).

Un cambio que modificaría páginas liberadas (renombrar un dispositivo o un cable, un
identificador de la estructura, una celda de una tabla, un símbolo en una página, los códigos
de letras) no se rechaza sin más: el editor indica qué páginas están liberadas y ofrece iniciar
la revisión siguiente. Sí conserva el aspecto de las páginas liberadas (una página bloqueada
sin revisión recibe antes su instantánea), inicia la revisión siguiente como borrador,
desbloquea solo las páginas indicadas y hace el cambio, todo en un único paso de deshacer;
libere la revisión de nuevo al terminar. Las páginas que retiene un subproyecto están bloqueadas
por otra razón y nunca se desbloquean así. En la línea de comandos y en MCP, cada comando que
cambia el proyecto admite el parámetro `start_revision` para ese sí; sin él, el rechazo nombra
las páginas y el parámetro.

## Flujo de liberación

Con aprobadores definidos (*Datos de proyecto › Revisiones… › Flujo de
aprobación*: nombres de usuario y el número de aprobaciones necesarias) una revisión
nueva empieza como borrador, se envía a revisión, los aprobadores la aprueban o la
rechazan (queda registrado con usuario, fecha y nota) y se libera una vez aprobada. Las
páginas modificadas de cualquier modo después del envío bloquean la liberación hasta que
la revisión se envía de nuevo (las aprobaciones anteriores quedan sin efecto).

## Líneas base y comparación / fusión

Una línea base guarda el proyecto completo (páginas, dispositivos,
artículos, cables, diseño del armario, ajustes); al liberar una revisión se guarda una
automáticamente. *Datos de proyecto › Comparar y líneas base…* compara el proyecto con
una línea base, con las páginas de una revisión o con otro archivo de proyecto: páginas
añadidas / eliminadas / modificadas (con los elementos modificados), dispositivos,
artículos, potenciales, cables, mazos, envolventes, regleteros, conectores, tarjetas de
PLC y secciones de ajustes. Las diferencias seleccionadas se adoptan.

Los comandos `compare_projects` y `verify_incoming` (línea de comandos, MCP, la pestaña
Plugins) enumeran los cambios objeto por objeto, por el ID de cada objeto: añadidos,
eliminados, cambiados y movidos, con cada propiedad cambiada y su valor antiguo y nuevo; un
dispositivo renombrado está cambiado, no eliminado y añadido. `verify_incoming` verifica un
proyecto entrante frente a una referencia (una línea base u otro proyecto) sin cambiar
ninguno de los dos: sus cambios, la comprobación de datos, los hallazgos de las
comprobaciones que la referencia no tiene y las reglas de planificación incumplidas.

## Revisión: comentarios y marcado en rojo

Comentarios en una posición de la página con estado (abierto, en
curso, resuelto, rechazado), autor, fecha y respuestas; marcado redline (por modificar) y
greenline (modificado conforme a obra) como línea, rectángulo, nube de revisión o texto.
Se dibujan en una capa propia (se muestra en pantalla, no en las exportaciones), se
enumeran en la pestaña *Comentarios* del navegador y se pueden añadir a páginas liberadas
y a páginas que otro usuario tiene bloqueadas. En el servidor de proyectos se fusionan
registro por registro, sin bloqueos.
Los **comentarios PDF** que un revisor ha hecho en una exportación PDF (Acrobat u otro
visor: notas, cuadros de texto, resaltados, formas, respuestas) se importan en la capa de
comentarios (*Comentarios › Importar comentarios PDF…*, comando `import_pdf_comments`);
los rectángulos y las líneas se convierten además en marcado redline, y los comentarios
importados anteriormente se omiten.

El nombre de los comentarios, respuestas, marcas, aprobaciones y revisiones nuevas, que
también se compara con los aprobadores, es un nombre que el servidor de proyectos conoce
(el usuario del proyecto compartido abierto, también con la sesión caducada, el
llamante que nombra un servidor detrás de Cloudflare Access, el usuario con la sesión
iniciada, un nombre de usuario escrito para el servidor); sin él, el nombre de *Ajustes ›
General* (también el creador de un proyecto nuevo), si no, el nombre de la cuenta de este
equipo o el creador del proyecto. Un nombre fijado allí cambia el nombre con el que se
comprueban las aprobaciones.

## Solicitudes de cambio

Solicitudes procedentes de dentro o de fuera del proyecto (número, título,
descripción, solicitante, origen, prioridad, estado, páginas y dispositivos afectados,
revisión que la implementa) con comentarios vinculados (*Datos de proyecto › Solicitudes de cambio…*). Intercambio
con otros sistemas como CSV (`Number;Title;Description;Requester;Origin;Date;Priority;
Status;Pages;Devices;Revision`) o JSON; la importación actualiza las solicitudes con un número conocido.
