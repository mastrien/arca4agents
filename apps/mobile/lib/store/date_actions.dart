import 'dart:convert';

import '../src/rust/api/arca.dart' as arca;
import 'store_core.dart';

/// Aniversários e datas acompanhadas.
mixin DateActions on StoreCore {
  Future<bool> addBirthday({
    required String name,
    String? group,
    required int month,
    required int day,
    int? year,
    String? note,
  }) =>
      run(
        () => arca.addBirthday(
          input: jsonEncode({
            'name': name,
            'group': ?group,
            'month': month,
            'day': day,
            'year': ?year,
            'note': ?note,
          }),
        ),
      );

  Future<bool> editBirthday(
    int id, {
    String? name,
    String? group,
    int? month,
    int? day,
    int? year,
    String? note,
  }) =>
      run(
        () => arca.editBirthday(
          id: id,
          changes: jsonEncode({
            'name': ?name,
            'group': ?group,
            'month': ?month,
            'day': ?day,
            'year': ?year,
            'note': ?note,
          }),
        ),
      );

  Future<bool> deleteBirthday(int id) => run(() => arca.deleteBirthday(id: id));

  Future<bool> addTrackedDate({
    required String title,
    required String date,
    String? project,
    String? note,
  }) =>
      run(
        () => arca.addTrackedDate(
          input: jsonEncode({
            'title': title,
            'date': date,
            'project': ?project,
            'note': ?note,
          }),
        ),
      );

  Future<bool> editTrackedDate(
    int id, {
    String? title,
    String? date,
    String? project,
    String? note,
  }) =>
      run(
        () => arca.editTrackedDate(
          id: id,
          changes: jsonEncode({
            'title': ?title,
            'date': ?date,
            'project': ?project,
            'note': ?note,
          }),
        ),
      );

  Future<bool> deleteTrackedDate(int id) => run(() => arca.deleteTrackedDate(id: id));
}
