// GENERATED CODE - DO NOT MODIFY BY HAND

part of 'attributes.dart';

// **************************************************************************
// JsonSerializableGenerator
// **************************************************************************

Attributes _$AttributesFromJson(Map<String, dynamic> json) => Attributes(
  key: json['key'] as bool,
  nullable: json['nullable'] as bool,
  unique: json['unique'] as bool,
  autoincrement: json['autoincrement'] as bool,
  defaultValue:
      json['defaultValue'] == null
          ? null
          : Data.fromJson(json['defaultValue'] as Map<String, dynamic>),
);

Map<String, dynamic> _$AttributesToJson(Attributes instance) =>
    <String, dynamic>{
      'key': instance.key,
      'nullable': instance.nullable,
      'unique': instance.unique,
      'autoincrement': instance.autoincrement,
      'defaultValue': instance.defaultValue,
    };
