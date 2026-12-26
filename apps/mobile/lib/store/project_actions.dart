import 'dart:convert';

import '../src/rust/api/arca.dart' as arca;
import 'store_core.dart';

/// Projetos.
mixin ProjectActions on StoreCore {
  Future<bool> addProject(String name, String policy, {bool? isPrivate}) =>
      run(() => arca.addProject(name: name, policy: policy, private: isPrivate));
  Future<bool> setPolicy(int id, String policy) => run(() => arca.editProject(id: id, changes: jsonEncode({'policy': policy})));
  Future<bool> setMuted(int id, bool muted) => run(() => arca.editProject(id: id, changes: jsonEncode({'muted': muted})));
  Future<bool> setPrivate(int id, bool isPrivate) => run(() => arca.editProject(id: id, changes: jsonEncode({'private': isPrivate})));
  Future<bool> setPrivateDefault(bool enabled) => run(() => arca.setPrivateDefault(enabled: enabled));
  Future<bool> deleteProject(int id) => run(() => arca.deleteProject(id: id));
}
