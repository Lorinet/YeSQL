import 'package:equatable/equatable.dart';
import 'package:json_annotation/json_annotation.dart';

import 'data.dart';
part 'attributes.g.dart';

@JsonSerializable()
class Attributes extends Equatable {
  final bool key;
  final bool nullable;
  final bool unique;
  final bool autoincrement;
  final Data? defaultValue;

  const Attributes({required this.key, required this.nullable, required this.unique, required this.autoincrement, required this.defaultValue});


  factory Attributes.fromJson(Map<String, dynamic> json) => _$AttributesFromJson(json);
  Map<String, dynamic> toJson() => _$AttributesToJson(this);

  @override
  List<Object?> get props => [key, nullable, unique, autoincrement];
}