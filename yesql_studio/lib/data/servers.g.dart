// GENERATED CODE - DO NOT MODIFY BY HAND

part of 'servers.dart';

// **************************************************************************
// JsonSerializableGenerator
// **************************************************************************

Servers _$ServersFromJson(Map<String, dynamic> json) => Servers(
  servers:
      (json['servers'] as List<dynamic>)
          .map((e) => Server.fromJson(e as Map<String, dynamic>))
          .toList(),
);

Map<String, dynamic> _$ServersToJson(Servers instance) => <String, dynamic>{
  'servers': instance.servers,
};
