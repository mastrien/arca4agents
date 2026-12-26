
List<T> parseList<T>(dynamic raw, T Function(Map<String, dynamic>) parse) =>
    (raw as List).map((e) => parse(e as Map<String, dynamic>)).toList();
