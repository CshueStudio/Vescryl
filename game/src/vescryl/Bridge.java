// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.util.Locale;

final class Bridge {
  static final System.Logger LOG = System.getLogger("Vescryl");
  static final boolean AVAILABLE = load("vescryl_core");

  static boolean load(String library) {
    String os = System.getProperty("os.name").toLowerCase(Locale.ROOT);
    String arch = System.getProperty("os.arch");
    if (!(os.startsWith("windows") || os.equals("linux"))
        || !(arch.equals("amd64") || arch.equals("x86_64"))) return false;
    String platform = os.equals("linux") ? "linux" : "windows";
    String name = System.mapLibraryName(library);
    String path = "/natives/" + platform + "-x86_64/" + name;
    try (var source = Bridge.class.getResourceAsStream(path)) {
      if (source == null) return false;
      var file = Files.createTempFile(library + "-", name.substring(name.lastIndexOf('.')));
      file.toFile().deleteOnExit();
      Files.copy(source, file, StandardCopyOption.REPLACE_EXISTING);
      System.load(file.toAbsolutePath().toString());
      LOG.log(System.Logger.Level.INFO, "Loaded {0} for {1}", library, platform);
      return true;
    } catch (IOException | LinkageError | SecurityException error) {
      LOG.log(System.Logger.Level.WARNING, "Unable to load " + library, error);
      return false;
    }
  }

  static native int update(ByteBuffer data, int count);

  static native int emit(ByteBuffer vertices, int quads);
}
