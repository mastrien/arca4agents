import 'dart:convert';

import 'package:mobile/src/rust/frb_generated.dart';

/// Um registro de `calls`: o comando do núcleo e o que ele recebeu.
typedef CoreCall = (String, Map<String, Object?>);

/// Núcleo de mentira: responde às leituras com os campos abaixo e guarda cada escrita em `calls`.
/// Um comando que não está aqui lança.
class FakeCore implements RustLibApi {
  final calls = <CoreCall>[];

  /// Mensagem com que a próxima escrita falha.
  String? failure;

  Map<String, Object?> boardJson = emptyBoard();
  Map<String, Object?> datesJson = emptyDates();
  List<Map<String, Object?>> peersJson = [];
  List<Map<String, Object?>> syncResults = [];
  Map<String, Object?>? overflow;

  void reset() {
    calls.clear();
    failure = null;
    boardJson = emptyBoard();
    datesJson = emptyDates();
    peersJson = [];
    syncResults = [];
    overflow = null;
  }

  /// O que a última escrita `name` recebeu.
  Map<String, Object?> sentTo(String name) => calls.lastWhere((c) => c.$1 == name).$2;

  Future<void> _write(String name, Map<String, Object?> arguments) async {
    if (failure case final message?) {
      failure = null;
      throw message;
    }
    calls.add((name, arguments));
  }

  Map<String, Object?> _decoded(String json) => jsonDecode(json) as Map<String, Object?>;

  // Leituras.

  @override
  Future<String> crateApiArcaBoard({String? project, String? authors}) async => jsonEncode(boardJson);

  @override
  Future<String> crateApiArcaDatesOverview({int? maxDays}) async => jsonEncode(datesJson);

  @override
  Future<String> crateApiArcaPeers() async => jsonEncode(peersJson);

  @override
  Future<String> crateApiArcaCartOverflow({required int id}) async => jsonEncode(overflow);

  @override
  Future<bool> crateApiArcaAttentionEnabled() async => false;

  // Datas.

  @override
  Future<int> crateApiArcaAddBirthday({required String input}) async {
    await _write('addBirthday', _decoded(input));
    return 1;
  }

  @override
  Future<void> crateApiArcaEditBirthday({required int id, required String changes}) =>
      _write('editBirthday', {'id': id, ..._decoded(changes)});

  @override
  Future<void> crateApiArcaDeleteBirthday({required int id}) => _write('deleteBirthday', {'id': id});

  @override
  Future<int> crateApiArcaAddTrackedDate({required String input}) async {
    await _write('addTrackedDate', _decoded(input));
    return 1;
  }

  @override
  Future<void> crateApiArcaEditTrackedDate({required int id, required String changes}) =>
      _write('editTrackedDate', {'id': id, ..._decoded(changes)});

  @override
  Future<void> crateApiArcaDeleteTrackedDate({required int id}) => _write('deleteTrackedDate', {'id': id});

  // Tarefas e sugestões.

  @override
  Future<int> crateApiArcaAddTask({required String input}) async {
    await _write('addTask', _decoded(input));
    return 7;
  }

  @override
  Future<void> crateApiArcaEditTask({required int id, required String changes}) =>
      _write('editTask', {'id': id, ..._decoded(changes)});

  @override
  Future<void> crateApiArcaMoveTask({required int id, required String status}) =>
      _write('moveTask', {'id': id, 'status': status});

  @override
  Future<void> crateApiArcaDeleteTask({required int id}) => _write('deleteTask', {'id': id});

  @override
  Future<void> crateApiArcaApproveSuggestion({required int id}) => _write('approve', {'id': id});

  @override
  Future<void> crateApiArcaRejectSuggestion({required int id, String? reason}) =>
      _write('reject', {'id': id, 'reason': reason});

  // Projetos e configurações.

  @override
  Future<int> crateApiArcaAddProject({required String name, required String policy, bool? private}) async {
    await _write('addProject', {'name': name, 'policy': policy, 'private': private});
    return 1;
  }

  @override
  Future<void> crateApiArcaEditProject({required int id, required String changes}) =>
      _write('editProject', {'id': id, ..._decoded(changes)});

  @override
  Future<void> crateApiArcaDeleteProject({required int id}) => _write('deleteProject', {'id': id});

  @override
  Future<String?> crateApiArcaSetCartAutoReturn({required bool enabled}) async {
    await _write('setCartAutoReturn', {'enabled': enabled});
    return enabled ? '2 tarefas já passaram do prazo' : null;
  }

  // Sincronização.

  @override
  Future<String> crateApiArcaPair({required String code}) async {
    await _write('pair', {'code': code});
    peersJson = [peer()];
    return '{}';
  }

  @override
  Future<void> crateApiArcaUnpair({required String device}) async {
    await _write('unpair', {'device': device});
    peersJson = [];
  }

  @override
  Future<String> crateApiArcaSyncNow() async {
    await _write('syncNow', const {});
    return jsonEncode(syncResults);
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => throw UnimplementedError('${invocation.memberName}');
}

Map<String, Object?> emptyBoard() => {
      'today': '2026-12-22',
      for (final key in ['shelf', 'cart', 'done', 'sessions', 'suggestions', 'projects']) key: <Object?>[],
    };

Map<String, Object?> emptyDates() => {'today': '2026-12-22', 'upcoming': <Object?>[], 'birthdays': <Object?>[]};

Map<String, Object?> project(String name, {bool muted = false}) => {
      'id': name.length,
      'name': name,
      'policy': 'OWN',
      'active_window': null,
      'folders': <String>[],
      'shelf': 0,
      'cart': 0,
      'done': 0,
      'muted': muted,
      'private': false,
    };

Map<String, Object?> peer({String? lastSyncedAt}) =>
    {'device': 'd1', 'name': 'PC da sala', 'url': 'http://pc:7377 http://10.0.0.2:7377', 'last_synced_at': lastSyncedAt};

/// Uma data próxima; `days` decide a faixa e o estado do prazo.
Map<String, Object?> upcoming(int id, String kind, String title, int days, {String? project, String? group, String? note, int? age}) => {
      'id': id,
      'kind': kind,
      'title': title,
      'date': '2026-12-25',
      'date_label': '25/12',
      'days_until': days,
      'due_label': 'prazo $days',
      'due_state': days < 0 ? 'overdue' : (days == 0 ? 'today' : 'upcoming'),
      'project': project,
      'group': group,
      'note': note,
      'turning_age': age,
    };

Map<String, Object?> birthday(int id, String name, String group, {int? year, int? age, String? note, int days = 20}) => {
      'id': id,
      'name': name,
      'group': group,
      'month': 3,
      'day': 5,
      'year': year,
      'note': note,
      'date_label': year == null ? '05/03' : '05/03/$year',
      'next_date': '2027-03-05',
      'days_until': days,
      'due_label': 'em $days dias',
      'due_state': days == 0 ? 'today' : 'upcoming',
      'turning_age': age,
    };
