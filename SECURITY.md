# Seguridad

## Reportar una vulnerabilidad

**No la publiques en un issue.** Envíala en privado desde [Reportar una vulnerabilidad](https://github.com/NotKyx/fly-hub/security/advisories/new).

Incluye la versión de Fly Hub, la versión de Windows y los pasos para reproducirla. No adjuntes contraseñas ni datos personales.

Solo recibe correcciones la [última versión publicada](https://github.com/NotKyx/fly-hub/releases/latest).

## Cómo se protege Fly Hub

- **Permisos:** corre como administrador porque Windows lo exige para llegar a la memoria RAM y a algunas placas. Al instalar en una carpeta propia llamada Fly Hub, los usuarios normales solo pueden leerla y ejecutarla.
- **Red:** el motor solo acepta conexiones del propio PC. La única conexión a internet es a GitHub, para buscar actualizaciones.
- **Actualizaciones:** se rechaza cualquier instalador que no esté firmado por Fly Labs.
- **Hardware:** solo se envían cambios a los componentes compatibles. Fly Hub no escribe firmware.
- **Privacidad:** no hay cuentas ni telemetría.
